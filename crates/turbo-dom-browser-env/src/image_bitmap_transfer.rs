//! ImageBitmap transfer for structured clone through `postMessage`.
//!
//! Scope narrowing (turbo-dom#673): this admits the transferable path only.
//! A bitmap listed in `postMessage(bmp, [bmp])` has its pixel snapshot captured
//! in the source realm, is pre-allocated in the destination realm via the
//! engine's `makeTransferredImageBitmap` factory, and the source is detached
//! once the destination is committed. A bitmap passed without a transfer list
//! currently rejects with `DataCloneError`: Chrome 158 deep-clones the pixel
//! record in that case (captured in the paired fixture under `noTransferList`)
//! and a later task extends this module with the clone path.
use super::*;
use std::cell::RefCell;

/// Pixels captured in the source realm before serialization. The byte budget
/// mirrors `storeSourcePixels` (≤ 4 MiB; `image_bitmap.js` caps a new bitmap
/// at 1 M pixels), so copying inline keeps the retained temporary bounded.
pub(super) struct BitmapSnapshot {
    width: u32,
    height: u32,
    bytes: Vec<u8>,
}

/// Per-clone side table: source bitmaps staged for transfer, their pixel
/// snapshots, and the pre-allocated destination bitmaps the reader returns.
#[derive(Default)]
pub(super) struct BitmapCopies {
    sources: RefCell<Vec<v8::Global<v8::Object>>>,
    snapshots: RefCell<Vec<BitmapSnapshot>>,
    moved: RefCell<Vec<Option<v8::Global<v8::Object>>>>,
}

impl BitmapCopies {
    pub(super) fn len(&self) -> usize {
        self.sources.borrow().len()
    }

    pub(super) fn contains<'s>(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        value: v8::Local<'s, v8::Value>,
    ) -> bool {
        self.sources
            .borrow()
            .iter()
            .any(|old| v8::Local::new(scope, old).strict_equals(value))
    }

    pub(super) fn position<'s>(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        object: v8::Local<'s, v8::Object>,
    ) -> Option<usize> {
        self.sources
            .borrow()
            .iter()
            .position(|old| v8::Local::new(scope, old).strict_equals(object.into()))
    }

    /// Resolve or create the destination bitmap for the entry at `index`.
    /// V8 forbids running JavaScript from `read_host_object`, so the reader
    /// pre-creates every destination in a `ContextScope` of the destination
    /// realm before calling `read_value`.
    pub(super) fn destination<'s>(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        index: usize,
    ) -> Option<v8::Local<'s, v8::Object>> {
        if let Some(value) = self.moved.borrow().get(index)?.as_ref() {
            return Some(v8::Local::new(scope, value));
        }
        let (width, height, bytes_handle) = {
            let snapshots = self.snapshots.borrow();
            let snap = snapshots.get(index)?;
            // Clone the snapshot bytes so the backing store owns them even if
            // a later read drains or replaces this entry.
            (
                snap.width,
                snap.height,
                snap.bytes.clone().into_boxed_slice(),
            )
        };
        let length = bytes_handle.len();
        let store = v8::ArrayBuffer::new_backing_store_from_boxed_slice(bytes_handle).make_shared();
        let buffer = v8::ArrayBuffer::with_backing_store(scope, &store);
        let view = v8::Uint8Array::new(scope, buffer, 0, length)?;
        let namespace = engine_namespace(scope)?;
        let name = v8::String::new(scope, "makeTransferredImageBitmap")?;
        let factory =
            v8::Local::<v8::Function>::try_from(namespace.get(scope, name.into())?).ok()?;
        let receiver = v8::undefined(scope);
        let w = v8::Integer::new_from_unsigned(scope, width);
        let h = v8::Integer::new_from_unsigned(scope, height);
        let bitmap = v8::Local::<v8::Object>::try_from(factory.call(
            scope,
            receiver.into(),
            &[w.into(), h.into(), view.into()],
        )?)
        .ok()?;
        self.moved.borrow_mut()[index] = Some(v8::Global::new(scope, bitmap));
        Some(bitmap)
    }

    /// Detach every source bitmap. Called once the destination realm has
    /// committed. A source without a pixel record is skipped (already closed).
    pub(super) fn detach_sources(&self, scope: &mut v8::PinScope) {
        let sources = self.sources.borrow();
        for source in sources.iter() {
            let bitmap = v8::Local::new(scope, source);
            set_canvas_image_source_state(
                scope,
                bitmap,
                CanvasImageSourceState::DetachedImageBitmap,
            );
        }
    }

    /// Capture a pixel snapshot and record the bitmap. The caller verifies
    /// that the item appears once and is not already staged.
    pub(super) fn push<'s>(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        bitmap: v8::Local<'s, v8::Object>,
    ) -> bool {
        let Some(snapshot) = pixel_snapshot(scope, bitmap) else {
            return false;
        };
        self.sources
            .borrow_mut()
            .push(v8::Global::new(scope, bitmap));
        self.snapshots.borrow_mut().push(snapshot);
        self.moved.borrow_mut().push(None);
        true
    }
}

/// Return the raw brand integer on an object's `CanvasImageSource` slot.
/// A non-bitmap object answers `0` (`CanvasImageSourceState` has no zero).
pub(super) fn brand_state<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
) -> i32 {
    let name = v8::String::new(scope, "turbo-dom.CanvasImageSource.brand").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    object
        .get_private(scope, key)
        .and_then(|value| value.int32_value(scope))
        .unwrap_or(0)
}

/// Does the object carry the live `ImageBitmap` brand? A detached bitmap
/// (state 3) returns false — transfer of a closed bitmap rejects per Chrome.
pub(super) fn is_live_image_bitmap<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
) -> bool {
    brand_state(scope, object) == CanvasImageSourceState::ImageBitmap as i32
}

/// Does the object carry any bitmap brand (live or detached)? Used to reject
/// a non-transferable bitmap in `write_host_object`, so a detached bitmap
/// passed outside a transfer list throws `DataCloneError` instead of serializing
/// as an empty plain object.
pub(super) fn is_image_bitmap_brand<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
) -> bool {
    let state = brand_state(scope, object);
    state == CanvasImageSourceState::ImageBitmap as i32
        || state == CanvasImageSourceState::DetachedImageBitmap as i32
}

fn pixel_snapshot<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    bitmap: v8::Local<'s, v8::Object>,
) -> Option<BitmapSnapshot> {
    let name = v8::String::new(scope, "turbo-dom.CanvasImageSource.pixels").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    let record = v8::Local::<v8::Object>::try_from(bitmap.get_private(scope, key)?).ok()?;
    let width_key = v8::String::new(scope, "width")?;
    let height_key = v8::String::new(scope, "height")?;
    let rgba_key = v8::String::new(scope, "rgba")?;
    let width = record.get(scope, width_key.into())?.uint32_value(scope)?;
    let height = record.get(scope, height_key.into())?.uint32_value(scope)?;
    let array = v8::Local::<v8::Array>::try_from(record.get(scope, rgba_key.into())?).ok()?;
    let length = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if length > 4 * 1024 * 1024 || array.length() as usize != length {
        return None;
    }
    let mut bytes = Vec::with_capacity(length);
    for i in 0..length {
        let byte = array.get_index(scope, i as u32)?.uint32_value(scope)?;
        bytes.push(byte as u8);
    }
    Some(BitmapSnapshot {
        width,
        height,
        bytes,
    })
}
