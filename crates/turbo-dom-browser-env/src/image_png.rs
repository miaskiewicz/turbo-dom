//! Bounded data-PNG source bytes. No network, color transforms or animation.
use super::*;
use turbo_dom_layout::image::{decode_data_url, PngBudget, PngColor, PngFrame};

fn decode(url: &str) -> Result<(u32, u32, Vec<u8>), &'static str> {
    if url.len() > 8 * 1024 * 1024 {
        return Err("unsupported");
    }
    let url = url.split('#').next().unwrap_or(url);
    let data = decode_data_url(url).ok_or("broken")?;
    if !data
        .mime
        .split(';')
        .next()
        .unwrap_or("")
        .eq_ignore_ascii_case("image/png")
    {
        return Err("unsupported");
    }
    let bytes = data.bytes;
    if bytes.len() > 6 * 1024 * 1024 {
        return Err("unsupported");
    }
    if bytes.get(..8) != Some(b"\x89PNG\r\n\x1a\n") {
        return Err("broken");
    }
    let mut at = 8usize;
    let mut dimensions = None;
    let mut ended = false;
    let mut color = None;
    let mut saw_data = false;
    let mut transparency = false;
    let mut depth = 0;
    let mut palette = false;
    while at < bytes.len() {
        let header = bytes.get(at..at + 8).ok_or("broken")?;
        let length = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        let end = at
            .checked_add(12)
            .and_then(|n| n.checked_add(length))
            .ok_or("broken")?;
        let chunk = bytes.get(at..end).ok_or("broken")?;
        let mut crc = !0u32;
        for byte in &chunk[4..8 + length] {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
            }
        }
        if !crc != u32::from_be_bytes(chunk[8 + length..].try_into().unwrap()) {
            return Err("broken");
        }
        match &header[4..] {
            b"IHDR" if dimensions.is_none() && at == 8 && length == 13 => {
                let w = u32::from_be_bytes(chunk[8..12].try_into().unwrap());
                let h = u32::from_be_bytes(chunk[12..16].try_into().unwrap());
                if w == 0 || h == 0 {
                    return Err("broken");
                }
                if w > 8192 || h > 8192 || u64::from(w) * u64::from(h) > 1_048_576 {
                    return Err("unsupported");
                }
                let valid = match chunk[17] {
                    0 => matches!(chunk[16], 1 | 2 | 4 | 8 | 16),
                    3 => matches!(chunk[16], 1 | 2 | 4 | 8),
                    4 => matches!(chunk[16], 8 | 16),
                    2 | 6 => chunk[16] == 8,
                    _ => false,
                };
                if !valid || chunk[18..20] != [0, 0] || chunk[20] > 1 {
                    return Err("unsupported");
                }
                depth = chunk[16];
                dimensions = Some((w, h));
                color = Some(chunk[17]);
            }
            b"PLTE" if color == Some(3) && !saw_data && !palette && length == 3usize << depth => {
                palette = true;
            }
            b"IDAT" if dimensions.is_some() && (color != Some(3) || palette) => {
                saw_data = true;
            }
            b"tRNS"
                if color == Some(0)
                    && depth <= 8
                    && !saw_data
                    && !transparency
                    && length == 2
                    && chunk[8] == 0
                    && usize::from(chunk[9]) < 1usize << depth =>
            {
                transparency = true;
            }
            b"tRNS"
                if color == Some(2)
                    && depth == 8
                    && !saw_data
                    && !transparency
                    && length == 6
                    && chunk[8] == 0
                    && chunk[10] == 0
                    && chunk[12] == 0 =>
            {
                transparency = true;
            }
            b"tRNS"
                if color == Some(3)
                    && palette
                    && !saw_data
                    && !transparency
                    && length > 0
                    && length <= 1usize << depth =>
            {
                transparency = true;
            }
            b"IEND" if length == 0 && dimensions.is_some() && end == bytes.len() => {
                ended = true;
            }
            b"sRGB" if length == 1 && chunk[8] <= 3 => {}
            _ => return Err("unsupported"),
        }
        at = end;
    }
    if !ended {
        return Err("broken");
    }
    let (width, height) = dimensions.ok_or("broken")?;
    let frame = PngFrame::decode(&bytes, PngBudget::PngDefault).ok_or("broken")?;
    if frame.width != width || frame.height != height {
        return Err("broken");
    }
    let mut rgba = if frame.sixteen_bit {
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for sample in frame.samples.chunks_exact(frame.color.channels() * 2) {
            let alpha = match frame.color {
                PngColor::GrayAlpha => u16::from_be_bytes([sample[2], sample[3]]),
                PngColor::Gray => u16::MAX,
                _ => return Err("unsupported"),
            };
            if alpha == 0 {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            if alpha != u16::MAX {
                return Err("unsupported");
            }
            // Chrome strips the low byte of gray samples.
            pixels.extend_from_slice(&[sample[0], sample[0], sample[0], 255]);
        }
        pixels
    } else {
        frame.to_rgba8()
    };
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            px[..3].fill(0);
        }
    }
    Ok((width, height, rgba))
}

fn native<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let operation = args.get(0).to_rust_string_lossy(scope);
    if operation == "decode" {
        let Ok(input) = v8::Local::<v8::String>::try_from(args.get(1)) else {
            return;
        };
        let result = if input.length() > 8 * 1024 * 1024 {
            Err("unsupported")
        } else {
            decode(&input.to_rust_string_lossy(scope))
        };
        let out = v8::Object::new(scope);
        let null = v8::null(scope);
        out.set_prototype(scope, null.into());
        let status = match &result {
            Ok(_) => "ready",
            Err(status) => status,
        };
        let status = v8::String::new(scope, status).unwrap();
        set_prop(scope, out, "status", status.into());
        if let Ok((width, height, rgba)) = result {
            let width = v8::Integer::new_from_unsigned(scope, width);
            let height = v8::Integer::new_from_unsigned(scope, height);
            set_prop(scope, out, "width", width.into());
            set_prop(scope, out, "height", height.into());
            let length = rgba.len();
            let store =
                v8::ArrayBuffer::new_backing_store_from_boxed_slice(rgba.into_boxed_slice())
                    .make_shared();
            let buffer = v8::ArrayBuffer::with_backing_store(scope, &store);
            let view = v8::Uint8Array::new(scope, buffer, 0, length).unwrap();
            set_prop(scope, out, "rgba", view.into());
        }
        rv.set(out.into());
        return;
    }
    let Ok(image) = v8::Local::<v8::Object>::try_from(args.get(1)) else {
        return;
    };
    let _owner = DomScope::for_object(scope, image);
    if collection_records::image_creation_service(scope, image).is_none() {
        return;
    }
    match operation.as_str() {
        "active" => rv.set_bool(DOM.with(|state| {
            state
                .borrow()
                .as_ref()
                .is_some_and(|state| state.browsing_context)
        })),
        "owner" => {
            let owner = v8::BigInt::new_from_u64(scope, DOM_ID.with(std::cell::Cell::get));
            rv.set(owner.into());
        }
        "microtask" => {
            if let Ok(callback) = v8::Local::<v8::Function>::try_from(args.get(2)) {
                scope.enqueue_microtask(callback);
            }
        }
        "schedule" => {
            if let Ok(callback) = v8::Local::<v8::Function>::try_from(args.get(2)) {
                rv.set_bool(html_popover::schedule_after(scope, callback, 0));
            }
        }
        "dispatch" => {
            if let Ok(event) = v8::Local::<v8::Object>::try_from(args.get(2)) {
                dispatch_host_event(scope, event, image);
            }
        }
        _ => {}
    }
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__imagePngNative", native);
    run_js(scope, include_str!("image_png.js"));
}

/// The host captured its task driver: parsed inline sources can now start.
pub(super) fn activate(scope: &mut v8::PinScope) {
    let context = scope.get_current_context();
    let _owner = DomScope::enter(context.get_slot::<DomContextId>().map_or(0, |id| id.0));
    let Some(root) = with_tree(|tree| tree.root()) else {
        return;
    };
    let document = wrap(scope, root);
    let global = scope.get_current_context().global(scope);
    let Some(namespace) = crate_surface::engine_namespace_of(scope, global) else {
        return;
    };
    let key = v8::String::new(scope, "imagePngActivate").unwrap();
    let Some(callback) = namespace
        .get_own_property_descriptor(scope, key.into())
        .and_then(|value| value.to_object(scope))
        .and_then(|descriptor| {
            let key = v8::String::new(scope, "value").unwrap();
            descriptor.get(scope, key.into())
        })
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return;
    };
    let receiver = v8::undefined(scope);
    callback.call(scope, receiver.into(), &[document.into()]);
}

/// Capture only real image wrappers before insertion callbacks can move them.
pub(super) fn collect<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    roots: &[Handle],
) -> Vec<v8::Local<'s, v8::Object>> {
    let allowed = html_popover::has_scheduler()
        || DOM.with(|state| {
            state
                .borrow()
                .as_ref()
                .is_some_and(|state| !state.browsing_context)
        });
    if !allowed || scope.is_execution_terminating() {
        return Vec::new();
    }
    let images = with_tree(|tree| {
        let mut pending = roots.to_vec();
        let mut images = Vec::new();
        while let Some(node) = pending.pop() {
            if tree.node_type_id(node) == 1
                && tree.namespace_id(node) == 0
                && tree.local_name(node) == Some("img")
            {
                images.push(node);
            }
            pending.extend(tree.children(node));
            if let Some(shadow) = tree.shadow_root(node) {
                pending.push(shadow);
            }
        }
        images
    })
    .unwrap_or_default();
    images.into_iter().map(|node| wrap(scope, node)).collect()
}

pub(super) fn start<'s>(scope: &mut v8::PinScope<'s, '_>, images: &[v8::Local<'s, v8::Object>]) {
    for &image in images {
        if scope.is_execution_terminating() {
            return;
        }
        collection_records::image_service_call(scope, image, "ensure");
    }
}

pub(super) fn discover(scope: &mut v8::PinScope, root: v8::Local<v8::Object>) {
    let _owner = DomScope::for_object(scope, root);
    let Some(handle) = handle_of(scope, root) else {
        return;
    };
    let images = collect(scope, &[handle]);
    start(scope, &images);
}
