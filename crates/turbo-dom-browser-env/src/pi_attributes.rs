//! ProcessingInstruction pseudo-attributes backed by the owning tree.
use super::*;

pub(super) fn dispatch(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(node) = receiver_handle(scope, &args, &[7]) else {
        return;
    };
    let op = args.get(0).int32_value(scope).unwrap_or(-1);
    let name = if op >= 2 {
        match dom_units(scope, args.get(1)) {
            Some(x) => x,
            None => return,
        }
    } else {
        Vec::new()
    };
    // Current DOM accepts values outside XML Char. The pinned WPT
    // checks target a newer proposal, not the retrieved DOM setter.
    let value = if op == 4 {
        match dom_units(scope, args.get(2)) {
            Some(x) => x,
            None => return,
        }
    } else {
        Vec::new()
    };
    if matches!(op, 4 | 6) && !valid_attribute_name(scope, &name) {
        return;
    }
    let Some(mut attrs) = with_tree(|tree| tree.processing_instruction_attributes(node)).flatten()
    else {
        return;
    };
    let index = attrs.iter().position(|(key, _)| *key == name);
    let range =
        with_tree(|tree| tree.uses_standard(DomDecision::PiAttributeRange)).unwrap_or(false);
    let toggle = with_tree(|tree| tree.uses_standard(DomDecision::PiToggleReturn)).unwrap_or(false);
    let toggle_result = if args.get(3).is_undefined() {
        index.is_none()
    } else {
        args.get(3).is_true()
    };
    match op {
        0 => rv.set(v8::Boolean::new(scope, !attrs.is_empty()).into()),
        1 => {
            // Build all elements at once, bypassing page-patched prototype setters.
            let rows: Vec<v8::Local<v8::Value>> = attrs
                .iter()
                .map(|(key, _)| unit_string(scope, key).into())
                .collect();
            rv.set(v8::Array::new_with_elements(scope, &rows).into());
        }
        2 => {
            if let Some(i) = index {
                rv.set(unit_string(scope, &attrs[i].1).into());
            } else {
                rv.set(v8::null(scope).into());
            }
        }
        3 => rv.set(v8::Boolean::new(scope, index.is_some()).into()),
        // DOM-DEVIATION:pi-toggle-return: Chrome 158 returns undefined, not the DOM boolean.
        4..=6 => {
            let change = match op {
                4 => {
                    if let Some(i) = index {
                        attrs[i].1 = value;
                    } else {
                        attrs.push((name, value));
                    }
                    true
                }
                5 => {
                    if let Some(i) = index {
                        attrs.remove(i);
                        true
                    } else {
                        false
                    }
                }
                _ => {
                    let force = args.get(3);
                    let add = if force.is_undefined() {
                        index.is_none()
                    } else {
                        force.is_true()
                    };
                    if add && index.is_none() {
                        attrs.push((name, Vec::new()));
                        true
                    } else if !add && index.is_some() {
                        attrs.remove(index.unwrap());
                        true
                    } else {
                        false
                    }
                }
            };
            if change {
                let xml = with_tree(Tree::root)
                    .map(|root| wrap(scope, root))
                    .is_some_and(|doc| dom_implementation::is_xml_document(scope, doc));
                let serialized = with_tree(|tree| {
                    tree.serialize_processing_instruction_attributes_for_mode(&attrs, xml)
                })
                .unwrap();
                // DOM-DEVIATION:pi-attribute-range: Chrome leaves existing Range boundaries unchanged.
                if range {
                    let old_length = character_units(node).len();
                    replace_character_data(scope, node, 0, old_length, &serialized);
                } else {
                    with_tree_mut(|tree| tree.set_text_content_utf16(node, &serialized));
                }
                with_tree(|tree| tree.set_processing_instruction_attribute_cache(node, attrs));
            }
            if op == 6 && toggle {
                rv.set_bool(toggle_result);
            }
        }
        _ => {}
    }
}
