//! Parser mutations retain previous-child boundary anchors, as Blink's
//! RangeBoundaryPoint does. Private V8 edges retain wrappers only with the Range.
use super::*;

const POINTS: [(&str, &str); 2] = [
    ("startContainer", "startOffset"),
    ("endContainer", "endOffset"),
];
fn key<'s>(scope: &mut v8::PinScope<'s, '_>, name: &str) -> v8::Local<'s, v8::Private> {
    let name = v8::String::new(scope, &format!("turbo.range.parser.{name}")).unwrap();
    v8::Private::for_api(scope, Some(name))
}
fn cache<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    record: v8::Local<v8::Object>,
    name: &str,
) -> Option<v8::Local<'s, v8::Array>> {
    let key = key(scope, name);
    v8::Local::<v8::Array>::try_from(record.get_private(scope, key)?).ok()
}
pub(super) fn has_boundary(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    offset: &str,
) -> bool {
    cache(scope, record, offset).is_some()
}
pub(in crate::browser_env) fn clear_boundary(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    name: &str,
) {
    let key = key(scope, name);
    record.delete_private(scope, key);
}
fn current<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    record: v8::Local<v8::Object>,
    container: &str,
    offset: &str,
) -> Option<(v8::Local<'s, v8::Object>, u32)> {
    let node = v8::Local::<v8::Object>::try_from(get_prop(scope, record, container)?).ok()?;
    let position = get_prop(scope, record, offset)?.uint32_value(scope)?;
    Some((node, position))
}
fn refresh(scope: &mut v8::PinScope, record: v8::Local<v8::Object>, container: &str, offset: &str) {
    let Some(saved) = cache(scope, record, offset) else {
        return;
    };
    let Some((node, position)) = current(scope, record, container, offset) else {
        return;
    };
    let valid = saved
        .get_index(scope, 0)
        .is_some_and(|old| old.strict_equals(node.into()))
        && saved
            .get_index(scope, 1)
            .and_then(|old| old.uint32_value(scope))
            == Some(position);
    if !valid {
        clear_boundary(scope, record, offset);
        return;
    }
    let owner = dom_id_of(scope, node);
    let version = {
        let _owner = DomScope::for_object(scope, node);
        with_tree(|tree| tree.version).unwrap_or(0)
    };
    if saved
        .get_index(scope, 3)
        .and_then(|value| v8::Local::<v8::BigInt>::try_from(value).ok())
        .is_some_and(|value| value.u64_value().0 == version)
        && saved
            .get_index(scope, 4)
            .and_then(|value| v8::Local::<v8::BigInt>::try_from(value).ok())
            .is_some_and(|value| value.u64_value().0 == owner)
    {
        return;
    }
    let Some(before) = saved.get_index(scope, 2) else {
        return;
    };
    let next = if before.is_null() {
        0
    } else {
        let Ok(before) = v8::Local::<v8::Object>::try_from(before) else {
            return;
        };
        let _owner = DomScope::for_object(scope, before);
        let Some(handle) = handle_of(scope, before) else {
            return;
        };
        with_tree(|tree| {
            tree.parent(handle)
                .and_then(|parent| {
                    tree.children(parent)
                        .iter()
                        .position(|&child| child == handle)
                })
                .unwrap_or(0)
                + 1
        })
        .unwrap_or(position as usize) as u32
    };
    let next = v8::Integer::new_from_unsigned(scope, next);
    set_prop(scope, record, offset, next.into());
    saved.set_index(scope, 1, next.into());
    let version = v8::BigInt::new_from_u64(scope, version);
    saved.set_index(scope, 3, version.into());
    let owner = v8::BigInt::new_from_u64(scope, owner);
    saved.set_index(scope, 4, owner.into());
}
pub(in crate::browser_env) fn read_parser_record(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    clear: Option<&str>,
) {
    if let Some(name @ ("collapseStart" | "collapseEnd")) = clear {
        let source = if name == "collapseStart" {
            "startOffset"
        } else {
            "endOffset"
        };
        let target = if name == "collapseStart" {
            "endOffset"
        } else {
            "startOffset"
        };
        copy_boundary(scope, record, source, record, target);
        return;
    }
    for (container, offset) in POINTS {
        if clear.is_some_and(|name| name == "both" || name == offset) {
            clear_boundary(scope, record, offset);
        } else {
            refresh(scope, record, container, offset);
        }
    }
}
fn live<'s>(scope: &mut v8::PinScope<'s, '_>) -> Vec<v8::Local<'s, v8::Object>> {
    records(scope)
        .0
        .borrow()
        .iter()
        .filter(|entry| entry.editor.is_none())
        .filter_map(|entry| entry.record.to_local(scope))
        .collect()
}
fn remember(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    container: &str,
    offset: &str,
) {
    if cache(scope, record, offset).is_some() {
        return;
    }
    let Some((node, position)) = current(scope, record, container, offset) else {
        return;
    };
    if dom_id_of(scope, node) != DOM_ID.with(|id| id.get()) {
        return;
    }
    let Some(handle) = handle_of(scope, node) else {
        return;
    };
    let Some(before) = with_tree(|tree| {
        if matches!(tree.node_type_id(handle), 3 | 4 | 7 | 8) {
            return None;
        }
        Some(
            position
                .checked_sub(1)
                .and_then(|index| tree.children(handle).get(index as usize).copied()),
        )
    })
    .flatten() else {
        return;
    };
    let before = before
        .map(|handle| wrap(scope, handle).into())
        .unwrap_or_else(|| v8::null(scope).into());
    let number = v8::Integer::new_from_unsigned(scope, position);
    let version = v8::BigInt::new_from_u64(scope, with_tree(|tree| tree.version).unwrap_or(0));
    let owner = dom_id_of(scope, node);
    let owner = v8::BigInt::new_from_u64(scope, owner);
    let saved = v8::Array::new_with_elements(
        scope,
        &[
            node.into(),
            number.into(),
            before,
            version.into(),
            owner.into(),
        ],
    );
    let key = key(scope, offset);
    record.set_private(scope, key, saved.into());
}
pub(in crate::browser_env) fn prepare_parser(scope: &mut v8::PinScope) {
    for record in live(scope) {
        read_parser_record(scope, record, None);
        for (container, offset) in POINTS {
            remember(scope, record, container, offset);
        }
    }
}
pub(in crate::browser_env) fn refresh_parser_records(scope: &mut v8::PinScope) {
    for record in live(scope) {
        read_parser_record(scope, record, None);
    }
}
pub(in crate::browser_env) fn removing_anchor(scope: &mut v8::PinScope, node: Handle) {
    let owner = DOM_ID.with(|id| id.get());
    let previous = with_tree(|tree| tree.previous_sibling(node)).flatten();
    for record in live(scope) {
        read_parser_record(scope, record, None);
        for (_, offset) in POINTS {
            let Some(saved) = cache(scope, record, offset) else {
                continue;
            };
            let Some(before) = saved
                .get_index(scope, 2)
                .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
            else {
                continue;
            };
            if dom_id_of(scope, before) != owner || handle_of(scope, before) != Some(node) {
                continue;
            }
            let value = previous
                .map(|node| wrap(scope, node).into())
                .unwrap_or_else(|| v8::null(scope).into());
            saved.set_index(scope, 2, value);
        }
    }
}
fn copy_boundary(
    scope: &mut v8::PinScope,
    source: v8::Local<v8::Object>,
    from: &str,
    target: v8::Local<v8::Object>,
    to: &str,
) {
    let Some(saved) = cache(scope, source, from) else {
        clear_boundary(scope, target, to);
        return;
    };
    let values = (0..5)
        .filter_map(|index| saved.get_index(scope, index))
        .collect::<Vec<_>>();
    let copied = v8::Array::new_with_elements(scope, &values);
    let key = key(scope, to);
    target.set_private(scope, key, copied.into());
}
pub(in crate::browser_env) fn clone_parser_record(
    scope: &mut v8::PinScope,
    source: v8::Local<v8::Object>,
    target: v8::Local<v8::Object>,
) {
    // Clone reconstructs boundaries from the current container and offset. It
    // does not inherit an anchor that the parser moved out of that container.
    for (container, offset) in POINTS {
        if cache(scope, source, offset).is_none() {
            continue;
        }
        let Some((node, _)) = current(scope, target, container, offset) else {
            continue;
        };
        let _owner = DomScope::for_object(scope, node);
        remember(scope, target, container, offset);
    }
}
