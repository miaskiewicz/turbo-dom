//! Replay parser effects only for wrappers that moved to another native tree.
//! Ordinary streams mutate their live tree directly and take no copying path.
use super::*;
use rustc_hash::{FxHashMap, FxHashSet};
use turbo_dom_parser::rtdom::tree::FragmentMutation;

fn live_key(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> (u64, Handle) {
    let owner = dom_id_of(scope, object);
    let _owner = DomScope::enter(owner);
    (
        owner,
        handle_of(scope, object).expect("retained parser wrapper"),
    )
}
fn moved(
    scope: &mut v8::PinScope,
    state: &Parser,
    raw: Handle,
    object: v8::Local<v8::Object>,
) -> bool {
    live_key(scope, object) != (state.owner, raw)
}
fn descendants(root: Handle) -> Vec<Handle> {
    with_tree(|tree| {
        let mut nodes = Vec::new();
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            pending.extend(tree.children(node));
            nodes.push(node);
        }
        nodes
    })
    .unwrap_or_default()
}
fn reference(
    scope: &mut v8::PinScope,
    state: &mut Parser,
    parent: v8::Local<v8::Object>,
    raw: Option<Handle>,
) -> Option<Handle> {
    let object = raw.map(|raw| state.object(scope, raw))?;
    let (parent_owner, parent) = live_key(scope, parent);
    let (owner, node) = live_key(scope, object);
    let _owner = DomScope::enter(parent_owner);
    (owner == parent_owner && with_tree(|tree| tree.parent(node)) == Some(Some(parent)))
        .then_some(node)
}
pub(super) fn replay(
    scope: &mut v8::PinScope,
    state: &mut Parser,
    created: &[Handle],
    mutations: Vec<FragmentMutation>,
) {
    let mut created: FxHashSet<_> = created.iter().copied().collect();
    let mut copied = FxHashSet::default();
    let mut deferred: FxHashMap<Handle, Vec<FragmentMutation>> = FxHashMap::default();
    let mut pending = std::collections::VecDeque::from(mutations);
    while let Some(mutation) = pending.pop_front() {
        match mutation {
            FragmentMutation::Template { template, content } => {
                if copied.contains(&template) {
                    continue;
                }
                let template_object = state.object(scope, template);
                let raw_content = state.object(scope, content);
                let nodes = descendants(content);
                template_contents::realize(scope, template_object);
                let content_object =
                    template_contents::ensure(scope, template_object).expect("parser template");
                state
                    .wrappers
                    .insert(content, v8::Weak::new(scope, content_object));
                if raw_content.strict_equals(content_object.into()) {
                    copied.extend(nodes);
                } else {
                    with_tree_mut(|tree| tree.take_template_contents(template));
                }
            }
            FragmentMutation::Insert {
                parent,
                before,
                node,
            } => {
                if copied.contains(&node) {
                    continue;
                }
                let parent_object = state.object(scope, parent);
                if !moved(scope, state, parent, parent_object) {
                    if created.contains(&parent) {
                        deferred
                            .entry(parent)
                            .or_default()
                            .push(FragmentMutation::Insert {
                                parent,
                                before,
                                node,
                            });
                    }
                    continue;
                }
                let object = if created.remove(&node) {
                    let clone = with_tree_mut(|tree| clone_subtree(tree, node, false))
                        .expect("parser tree");
                    script_state::parsed(clone, true);
                    let object = wrap(scope, clone);
                    state.wrappers.insert(node, v8::Weak::new(scope, object));
                    if let Some(effects) = deferred.remove(&node) {
                        pending.push_front(FragmentMutation::Insert {
                            parent,
                            before,
                            node,
                        });
                        for effect in effects.into_iter().rev() {
                            pending.push_front(effect);
                        }
                        continue;
                    }
                    object
                } else {
                    state.object(scope, node)
                };
                template_contents::realize(scope, object);
                let before = reference(scope, state, parent_object, before);
                let (owner, parent) = live_key(scope, parent_object);
                let _owner = DomScope::enter(owner);
                if !dom_mutations::insert_inputs(
                    scope,
                    parent,
                    &[dom_mutations::Incoming::Node(object)],
                    before,
                    &[],
                ) {
                    return;
                }
            }
            FragmentMutation::Text {
                parent,
                before,
                node,
                units,
            } => {
                if copied.contains(&node) {
                    continue;
                }
                let parent_object = state.object(scope, parent);
                if !moved(scope, state, parent, parent_object) {
                    if created.contains(&parent) {
                        deferred
                            .entry(parent)
                            .or_default()
                            .push(FragmentMutation::Text {
                                parent,
                                before,
                                node,
                                units,
                            });
                    }
                    continue;
                }
                let before = reference(scope, state, parent_object, before);
                let (owner, parent) = live_key(scope, parent_object);
                let _owner = DomScope::enter(owner);
                let previous = with_tree(|tree| {
                    before.map_or_else(
                        || tree.last_child(parent),
                        |node| tree.previous_sibling(node),
                    )
                })
                .flatten();
                let previous =
                    previous.filter(|&node| with_tree(|tree| tree.node_type_id(node)) == Some(3));
                let text = if let Some(text) = previous {
                    let length = character_units(text).len();
                    replace_character_data(scope, text, length, 0, &units);
                    text
                } else {
                    let text = with_tree_mut(|tree| tree.create_text_node_utf16(&units))
                        .expect("live destination tree");
                    // Fresh text cannot form a cycle in an Element or DocumentFragment.
                    dom_mutations::insert(scope, parent, &[text], before, &[]);
                    text
                };
                let object = wrap(scope, text);
                state.wrappers.insert(node, v8::Weak::new(scope, object));
            }
            FragmentMutation::Remove { node } => {
                if copied.contains(&node) {
                    continue;
                }
                let object = state.object(scope, node);
                if !moved(scope, state, node, object) {
                    continue;
                }
                let (owner, node) = live_key(scope, object);
                let _owner = DomScope::enter(owner);
                if let Some(parent) = with_tree(|tree| tree.parent(node)).flatten() {
                    dom_mutations::insert(scope, parent, &[], None, &[node]);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "fragment_projection_tests.rs"]
mod tests;
