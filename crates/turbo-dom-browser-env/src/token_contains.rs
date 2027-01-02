//! Primitive Fast API overload for DOMTokenList.contains (turbo-dom#614).
use super::*;

#[cfg(test)]
pub(super) static FAST_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(test)]
pub(super) static SLOW_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn state<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    receiver: v8::Local<'s, v8::Object>,
) -> Option<(v8::Local<'s, v8::Object>, v8::Local<'s, v8::String>)> {
    let result = collection_records::get(scope, receiver)
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        .and_then(|record| {
            let kind = get_prop(scope, record, "kind")?;
            let expected = v8::String::new(scope, "DOMTokenList").unwrap();
            if !kind.strict_equals(expected.into()) {
                return None;
            }
            let owner =
                v8::Local::<v8::Object>::try_from(get_prop(scope, record, "owner")?).ok()?;
            let attribute =
                v8::Local::<v8::String>::try_from(get_prop(scope, record, "attribute")?).ok()?;
            Some((owner, attribute))
        });
    if result.is_none() && !scope.is_execution_terminating() {
        let message = v8::String::new(scope, "Illegal invocation").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
    }
    result
}

fn ascii_space(unit: u16) -> bool {
    matches!(unit, 9 | 10 | 12 | 13 | 32)
}

fn contains_units(value: &[u16], token: &[u16]) -> bool {
    !token.is_empty()
        && value
            .split(|unit| ascii_space(*unit))
            .any(|word| word == token)
}

fn contains_bytes(value: &str, token: &[u8]) -> bool {
    !token.is_empty()
        && value
            .split(|c| matches!(c, '\t' | '\n' | '\u{000c}' | '\r' | ' '))
            .any(|word| word.encode_utf16().eq(token.iter().copied().map(u16::from)))
}

fn slow<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut result: v8::ReturnValue<'s>,
) {
    #[cfg(test)]
    SLOW_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some((owner, _)) = state(scope, args.this()) else {
        return;
    };
    // Keep owner documents as Locals. The list already retains its owner;
    // any coercion-driven mutation uses its own native ownership boundary.
    let _owners = dom_ownership::pin_fast_read_owners(scope, owner, true);
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let Some(token) = dom_units(scope, args.get(0)) else {
        return;
    };
    // Coercion may mutate, adopt or retire the owner. Resolve after conversion.
    let Some((owner, attribute)) = state(scope, args.this()) else {
        return;
    };
    let _dom = DomScope::for_object(scope, owner);
    let Some(handle) = receiver_handle_object(scope, owner, &[1]) else {
        return;
    };
    let attribute = dom_units(scope, attribute.into()).unwrap();
    let found = with_tree(|tree| {
        tree.get_attribute_ns_units(handle, None, &attribute)
            .is_some_and(|value| contains_units(&value, &token))
    })
    .unwrap_or(false);
    result.set_bool(found);
}

fn fast(
    receiver: v8::Local<v8::Object>,
    token: *const v8::fast_api::FastApiOneByteString,
    options: &v8::fast_api::FastApiCallbackOptions,
) -> bool {
    #[cfg(test)]
    FAST_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Copy V8's movable Latin-1 storage before opening a scope or delivering work.
    // SAFETY: V8 matched the SeqOneByteString overload.
    let input = unsafe { &*token }.as_bytes();
    let mut short = [0u8; 64];
    let long;
    let token = if input.len() <= short.len() {
        short[..input.len()].copy_from_slice(input);
        &short[..input.len()]
    } else {
        long = input.to_vec();
        &long
    };
    fast_dom_value(
        receiver,
        options,
        "fast_token_contains",
        false,
        |scope, list| {
            let list = v8::Local::new(scope, list);
            let Some((owner, attribute)) = state(scope, list) else {
                return false;
            };
            // The list itself is not a Node. Pin its actual owner too, including
            // foreign documents, before any owner switch or allocation. This read
            // needs no deferred wrapper Global; it cannot move the owner.
            let _owners = dom_ownership::pin_fast_read_owners(scope, owner, true);
            let _dom = DomScope::for_object(scope, owner);
            let Some(handle) = receiver_handle_object(scope, owner, &[1]) else {
                return false;
            };
            let attribute = attribute.to_rust_string_lossy(scope);
            with_tree(|tree| {
                tree.get_attribute_ns_borrowed(handle, None, &attribute)
                    .is_some_and(|value| contains_bytes(value, token))
            })
            .unwrap_or(false)
        },
    )
}

const FAST: v8::fast_api::CFunction =
    v8::fast_api::CFunction::new(fast as _, &FAST_HAS_ATTRIBUTE_INFO.0);
static OVERLOADS: StaticFastOverloads = StaticFastOverloads([FAST]);

pub(super) fn register(scope: &mut v8::PinScope, namespace: v8::Local<v8::Object>) {
    // Same primitive signature as hasAttribute; all four retained Fast API
    // addresses enter the snapshot external-reference registry through this helper.
    let template = fast_method_template(
        scope,
        "contains",
        slow,
        &OVERLOADS,
        FAST_HAS_ATTRIBUTE_ARGS.as_ptr(),
    );
    // Invariant: this fresh, prototype-less template has no parent, accessors
    // or properties. V8 15.8.62.31 InstantiateFunction skips prototype creation;
    // ConfigureInstance returns the new function without fallible property work.
    // Its empty result is unreachable here, including pending host termination.
    let function = template
        .get_function(scope)
        .expect("empty native method template");
    set_prop(scope, namespace, "tokenListContains", function.into());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn token_contains_helpers_keep_ascii_space_and_utf16_exact() {
        assert!(!contains_bytes("", b""));
        assert!(!contains_bytes("one", b""));
        assert!(contains_bytes("one\u{b}two", b"one\x0btwo"));
        assert!(!contains_bytes("one\u{b}two", b"two"));
        assert!(contains_bytes("é £", &[233]));
        assert!(!contains_bytes("é £", &[195, 169]));
        assert!(!contains_units(&[], &[]));
        assert!(contains_units(&[0xd800], &[0xd800]));
        assert!(!contains_units(&[0xd800], &[0xfffd]));
    }
    #[test]
    fn token_contains_private_brand_errors_and_host_cancellation() {
        super::super::tests::init_v8();
        let isolate = &mut super::super::tests::plain_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html_checked(scope, "<!doctype html><body>");
        let receiver = v8::Object::new(scope);
        let record = v8::Object::new(scope);
        let kind = v8::String::new(scope, "Element").unwrap();
        set_prop(scope, record, "kind", kind.into());
        collection_records::set(scope, receiver, record.into());
        {
            v8::tc_scope!(let scope,scope);
            assert!(state(scope, receiver).is_none());
            assert!(scope.has_caught());
        }
        // Invalid host records must not become a guest-visible token-list brand.
        let kind = v8::String::new(scope, "DOMTokenList").unwrap();
        set_prop(scope, record, "kind", kind.into());
        for invalid_owner in [true, false] {
            let owner: v8::Local<v8::Value> = if invalid_owner {
                v8::Integer::new(scope, 42).into()
            } else {
                v8::Object::new(scope).into()
            };
            set_prop(scope, record, "owner", owner);
            let attribute = v8::Integer::new(scope, 42);
            set_prop(scope, record, "attribute", attribute.into());
            v8::tc_scope!(let scope,scope);
            assert!(state(scope, receiver).is_none());
            assert!(scope.has_caught());
        }
        // Cancellation can arrive before the private record lookup.
        let namespace = engine_namespace(scope).unwrap();
        let code = v8::String::new(scope, "0").unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        v8::tc_scope!(let scope,scope);
        scope.terminate_execution();
        assert!(script.run(scope).is_none());
        assert!(scope.is_execution_terminating());
        assert!(state(scope, receiver).is_none());
        register(scope, namespace);
        scope.cancel_terminate_execution();
    }
}
