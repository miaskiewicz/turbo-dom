//! Native WHATWG decoder state for the browser environment.
use super::*;
use encoding_rs::{CoderResult, Decoder, DecoderResult, Encoding, REPLACEMENT};
use std::{cell::Cell, rc::Rc};

struct Entry {
    _token: v8::Weak<v8::Object>,
    decoder: Rc<RefCell<Codec>>,
}
struct Codec {
    decoder: Decoder,
    pending: Vec<u8>,
    history: Vec<u8>,
}
#[derive(Default)]
struct Registry {
    next: Cell<u64>,
    entries: RefCell<rustc_hash::FxHashMap<u64, Entry>>,
}
fn registry(scope: &mut v8::PinScope) -> Rc<Registry> {
    if let Some(registry) = scope.get_slot::<Rc<Registry>>() {
        return registry.clone();
    }
    let registry = Rc::new(Registry::default());
    scope.set_slot(registry.clone());
    registry
}
fn id_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Private> {
    let name = v8::String::new(scope, "turbo.text-decoder.id").unwrap();
    v8::Private::for_api(scope, Some(name))
}
fn encoding(label: &str) -> Option<&'static Encoding> {
    Encoding::for_label(label.as_bytes()).filter(|enc| *enc != REPLACEMENT)
}
fn out_of_memory(scope: &mut v8::PinScope) {
    if let Some(message) = v8::String::new(scope, "TextDecoder input is too large") {
        let error = v8::Exception::range_error(scope, message);
        scope.throw_exception(error);
    }
}

pub(super) fn native<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let op = args.get(0).to_rust_string_lossy(scope);
    if op == "label" {
        let label = args.get(1).to_rust_string_lossy(scope);
        if let Some(enc) = encoding(&label) {
            if let Some(value) = v8::String::new(scope, &enc.name().to_ascii_lowercase()) {
                rv.set(value.into());
            }
        } else {
            rv.set(v8::null(scope).into());
        }
        return;
    }
    if op == "open" {
        let label = args.get(1).to_rust_string_lossy(scope);
        let Some(enc) = encoding(&label) else {
            rv.set(v8::null(scope).into());
            return;
        };
        let token = v8::Object::new(scope);
        let registry = registry(scope);
        let id = registry
            .next
            .get()
            .checked_add(1)
            .expect("decoder id space");
        registry.next.set(id);
        let key = id_key(scope);
        let value = v8::BigInt::new_from_u64(scope, id);
        if token.set_private(scope, key, value.into()) != Some(true) {
            return;
        }
        let owner = Rc::downgrade(&registry);
        let weak = v8::Weak::with_guaranteed_finalizer(
            scope,
            token,
            Box::new(move || {
                if let Some(registry) = owner.upgrade() {
                    registry.entries.borrow_mut().remove(&id);
                }
            }),
        );
        registry.entries.borrow_mut().insert(
            id,
            Entry {
                _token: weak,
                decoder: Rc::new(RefCell::new(Codec {
                    decoder: enc.new_decoder_without_bom_handling(),
                    pending: Vec::new(),
                    history: Vec::new(),
                })),
            },
        );
        rv.set(token.into());
        return;
    }
    assert_eq!(op, "decode", "private decoder operation");
    let Ok(token) = v8::Local::<v8::Object>::try_from(args.get(1)) else {
        return;
    };
    let key = id_key(scope);
    let Some(value) = token.get_private(scope, key) else {
        return;
    };
    let Ok(value) = v8::Local::<v8::BigInt>::try_from(value) else {
        return;
    };
    let id = value.u64_value().0;
    let registry = registry(scope);
    let decoder = registry
        .entries
        .borrow()
        .get(&id)
        .map(|entry| entry.decoder.clone());
    let Some(decoder) = decoder else {
        rv.set(v8::Boolean::new(scope, false).into());
        return;
    };
    let Ok(view) = v8::Local::<v8::ArrayBufferView>::try_from(args.get(2)) else {
        return;
    };
    let mut bytes = Vec::new();
    if bytes.try_reserve_exact(view.byte_length()).is_err() {
        out_of_memory(scope);
        return;
    }
    bytes.resize(view.byte_length(), 0);
    view.copy_contents(&mut bytes);
    let last = args.get(3).is_true();
    let fatal = args.get(4).is_true();
    let mut state = decoder.borrow_mut();
    if !state.pending.is_empty() {
        let mut pending = std::mem::take(&mut state.pending);
        if pending.try_reserve(bytes.len()).is_err() {
            out_of_memory(scope);
            return;
        }
        pending.extend_from_slice(&bytes);
        bytes = pending;
    }
    let Some(cap) = state.decoder.max_utf8_buffer_length(bytes.len()) else {
        out_of_memory(scope);
        return;
    };
    let mut out = String::new();
    if out.try_reserve_exact(cap).is_err() {
        out_of_memory(scope);
        return;
    }
    // Chrome 158 consumes the entire rejected UTF-16 chunk. A final odd
    // byte or unpaired high surrogate still belongs to the next chunk.
    let encoding = state.decoder.encoding();
    let ok = if fatal && encoding != encoding_rs::UTF_16LE && encoding != encoding_rs::UTF_16BE {
        let (result, read) = state
            .decoder
            .decode_to_string_without_replacement(&bytes, &mut out, last);
        if let DecoderResult::Malformed(_, after) = result {
            if !last {
                let offset = read.saturating_sub(after as usize);
                bytes.drain(..offset);
                let earlier = (after as usize).saturating_sub(read);
                if earlier > 0 {
                    let start = state.history.len().saturating_sub(earlier);
                    let mut pending = state.history[start..].to_vec();
                    if pending.try_reserve(bytes.len()).is_err() {
                        out_of_memory(scope);
                        return;
                    }
                    pending.extend_from_slice(&bytes);
                    bytes = pending;
                }
                state.pending = std::mem::take(&mut bytes);
                state.history.clear();
            }
        }
        if matches!(result, DecoderResult::InputEmpty) && !last {
            let start = bytes.len().saturating_sub(3);
            state.history.extend_from_slice(&bytes[start..]);
            if state.history.len() > 3 {
                let excess = state.history.len() - 3;
                state.history.drain(..excess);
            }
        }
        matches!(result, DecoderResult::InputEmpty)
    } else {
        let (result, _, malformed) = state.decoder.decode_to_string(&bytes, &mut out, last);
        if fatal && malformed {
            false
        } else {
            matches!(result, CoderResult::InputEmpty)
        }
    };
    if ok {
        if let Some(value) = v8::String::new(scope, &out) {
            rv.set(value.into());
        }
    } else if !last && dom_conformance(scope).uses_standard(DomDecision::TextDecoderFatalReset) {
        // DOM-DEVIATION:text-decoder-fatal-reset
        // Signal a fresh decoder and BOM check on the next call. Chrome
        // retains stream state after a fatal error with stream=true.
        rv.set_bool(true);
    } else {
        rv.set(v8::null(scope).into());
    }
}

#[cfg(test)]
pub(super) fn clear_registry_for_test(scope: &mut v8::PinScope) {
    registry(scope).entries.borrow_mut().clear();
}
