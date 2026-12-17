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

#[cfg(test)]
mod boundary_tests {
    use super::*;

    fn chunk(bytes: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
        bytes.extend_from_slice(&(body.len() as u32).to_be_bytes());
        bytes.extend_from_slice(kind);
        bytes.extend_from_slice(body);
        let mut crc = !0u32;
        for byte in kind.iter().chain(body) {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
            }
        }
        bytes.extend_from_slice(&(!crc).to_be_bytes());
    }

    fn png(width: u32, color: u8, end: bool) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut header = Vec::new();
        header.extend_from_slice(&width.to_be_bytes());
        header.extend_from_slice(&1u32.to_be_bytes());
        header.extend_from_slice(&[8, color, 0, 0, 0]);
        chunk(&mut bytes, b"IHDR", &header);
        if end {
            chunk(&mut bytes, b"IEND", &[]);
        }
        bytes
    }

    fn url(bytes: &[u8]) -> String {
        let mut url = String::from("data:image/png,");
        for byte in bytes {
            use std::fmt::Write;
            write!(url, "%{byte:02X}").unwrap();
        }
        url
    }

    #[test]
    fn png_decoder_bounds_encoded_and_decoded_inputs_independently() {
        assert_eq!(decode(&"x".repeat(8 * 1024 * 1024 + 1)), Err("unsupported"));
        assert_eq!(decode("data:image/jpeg,a"), Err("unsupported"));
        // Percent-encoded non-ASCII signature, then a cheap literal byte payload.
        let mut large = url(b"\x89PNG\r\n\x1a\n");
        large.push_str(&"a".repeat(6 * 1024 * 1024));
        assert!(large.len() < 8 * 1024 * 1024);
        assert_eq!(decode(&large), Err("unsupported"));
    }

    #[test]
    fn png_decoder_rejects_zero_dimensions_unknown_color_and_missing_end() {
        assert_eq!(decode(&url(&png(0, 6, true))), Err("broken"));
        assert_eq!(decode(&url(&png(1, 7, true))), Err("unsupported"));
        assert_eq!(decode(&url(&png(1, 6, false))), Err("broken"));
        assert_eq!(decode(&url(&png(1, 6, true))), Err("broken"));
    }

    #[test]
    fn png_native_bridge_rejects_invalid_calls_without_coercing_objects() {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html_checked(scope, "<!doctype html><body></body>");
        let native = v8::Function::new(scope, native).unwrap();
        let receiver = v8::undefined(scope);
        let decode = v8::String::new(scope, "decode").unwrap();
        let undefined = v8::undefined(scope);
        assert!(native
            .call(scope, receiver.into(), &[decode.into(), undefined.into()])
            .unwrap()
            .is_undefined());
        let operation = v8::String::new(scope, "unknown").unwrap();
        assert!(native
            .call(
                scope,
                receiver.into(),
                &[operation.into(), undefined.into()]
            )
            .unwrap()
            .is_undefined());
        let object = v8::Object::new(scope);
        assert!(native
            .call(scope, receiver.into(), &[operation.into(), object.into()])
            .unwrap()
            .is_undefined());
        let long = v8::String::new(scope, &"x".repeat(8 * 1024 * 1024 + 1)).unwrap();
        let result = native
            .call(scope, receiver.into(), &[decode.into(), long.into()])
            .unwrap()
            .to_object(scope)
            .unwrap();
        let status = v8::String::new(scope, "status").unwrap();
        assert_eq!(
            result
                .get(scope, status.into())
                .unwrap()
                .to_rust_string_lossy(scope),
            "unsupported"
        );
        assert!(result.get_prototype(scope).unwrap().is_null());
        reset();
    }

    #[test]
    fn png_host_discovery_ignores_non_dom_objects_and_unknown_image_operations() {
        crate::browser_env::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html_checked(scope, "<!doctype html><body></body>");
        let plain = v8::Object::new(scope);
        discover(scope, plain);
        let code = v8::String::new(scope, "new Image()").unwrap();
        let image = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let callback = v8::Function::new(scope, native).unwrap();
        let unknown = v8::String::new(scope, "unknown").unwrap();
        let receiver = v8::undefined(scope);
        assert!(callback
            .call(scope, receiver.into(), &[unknown.into(), image.into()])
            .unwrap()
            .is_undefined());
        {
            v8::tc_scope!(let scope, scope);
            scope.terminate_execution();
            start(scope, &[image]);
            assert!(scope.is_execution_terminating());
            scope.cancel_terminate_execution();
            scope.reset();
        }
        let key = v8::String::new(scope, "naturalWidth").unwrap();
        assert_eq!(
            image.get(scope, key.into()).unwrap().integer_value(scope),
            Some(0)
        );
        reset();
    }
}
