//! A base element freezes the document base when it becomes active, not when read.
use super::*;
use turbo_dom_parser::rtdom::{tree::StyleScope, DocumentCheckpoint};

#[cfg(test)]
thread_local! {
    pub(super) static WORK: std::cell::Cell<[usize; 3]> = const { std::cell::Cell::new([0; 3]) };
}
#[cfg(test)]
fn count_work(index: usize) {
    WORK.with(|work| {
        let mut counts = work.get();
        counts[index] += 1;
        work.set(counts);
    });
}

#[derive(Default)]
pub(super) struct State {
    members: Vec<(Handle, Option<String>, Option<String>)>,
    member_indices: rustc_hash::FxHashMap<Handle, (usize, u64)>,
    checkpoint: Option<DocumentCheckpoint>,
    fallback: Option<String>,
    clone_override: Option<String>,
    candidates: Vec<Handle>,
    connected: rustc_hash::FxHashSet<Handle>,
    allocated: u32,
    #[cfg(test)]
    pub(super) scanned_allocations: usize,
    frozen: Option<String>,
    // Parser attachment precedes the host installing the new document URL.
    seeded: bool,
}

impl State {
    pub(super) fn initial(tree: &Tree) -> Self {
        let mut state = Self {
            candidates: tree
                .handles()
                .filter(|&node| {
                    tree.node_type_id(node) == 1
                        && tree.namespace_id(node) == 0
                        && tree.local_name(node) == Some("base")
                })
                .collect(),
            allocated: tree.allocated_handle_limit(),
            ..Self::default()
        };
        state.refresh(tree, "about:blank", false);
        state
    }
    pub(super) fn set_fallback(&mut self, actual: &str, fallback: &str) {
        self.fallback = (actual != fallback).then(|| fallback.to_owned());
    }

    pub(super) fn seed(&mut self, tree: &Tree, fallback: &str) {
        if self.seeded || fallback.is_empty() || fallback == "about:blank" {
            return;
        }
        self.members.clear();
        self.frozen = None;
        self.refresh(tree, fallback, true);
        self.seeded = true;
    }

    // Structural base events include connected shadow trees; href/target changes
    // affect the base only in the light document. Inactive light bases also refresh it.
    pub(super) fn refresh(&mut self, tree: &Tree, fallback: &str, force: bool) {
        self.observe_allocations(tree);
        let checkpoint = tree.document_checkpoint();
        if !force && checkpoint.is_some() && self.checkpoint == checkpoint {
            return;
        }
        self.candidates.retain(|&node| tree.is_live(node));
        if !force && self.unchanged(tree) {
            self.checkpoint = checkpoint;
            return;
        }
        let mut members = self
            .candidates
            .iter()
            .filter(|&&node| light_depth(tree, node).is_some())
            .map(|&node| {
                (
                    node,
                    tree.get_attribute(node, "href").map(str::to_owned),
                    tree.get_attribute(node, "target").map(str::to_owned),
                )
            })
            .collect::<Vec<_>>();
        members.sort_unstable_by(|a, b| light_order(tree, a.0, b.0));
        let fallback = self.fallback.as_deref().unwrap_or(fallback);
        self.frozen = members
            .iter()
            .find_map(|(_, href, _)| href.as_ref())
            .filter(|href| {
                !href
                    .bytes()
                    .all(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0c))
            })
            .map(|href| freeze(fallback, href));
        self.connected = self
            .candidates
            .iter()
            .copied()
            .filter(|&node| document_connected(tree, node))
            .collect();
        self.member_indices.clear();
        self.member_indices
            .extend(members.iter().enumerate().map(|(index, (node, _, _))| {
                (
                    *node,
                    (index, tree.style_generation(*node, StyleScope::default())),
                )
            }));
        self.members = members;
        self.checkpoint = checkpoint;
    }
    fn unchanged(&mut self, tree: &Tree) -> bool {
        let mut connected = 0;
        let mut order_dirty = false;
        for &node in &self.candidates {
            #[cfg(test)]
            count_work(0);
            if document_connected(tree, node) != self.connected.contains(&node) {
                return false;
            }
            if light_depth(tree, node).is_none() {
                continue;
            }
            connected += 1;
            #[cfg(test)]
            count_work(1);
            let Some(&(index, proof)) = self.member_indices.get(&node) else {
                return false;
            };
            let (_, href, target) = &self.members[index];
            if tree.get_attribute(node, "href") != href.as_deref()
                || tree.get_attribute(node, "target") != target.as_deref()
            {
                return false;
            }
            order_dirty |= tree.style_generation(node, StyleScope::default()) != proof;
        }
        if connected != self.members.len() {
            return false;
        }
        if order_dirty {
            if !self
                .members
                .windows(2)
                .all(|pair| light_order(tree, pair[0].0, pair[1].0).is_lt())
            {
                return false;
            }
            for (node, (_, proof)) in &mut self.member_indices {
                *proof = tree.style_generation(*node, StyleScope::default());
            }
        }
        true
    }

    fn observe_allocations(&mut self, tree: &Tree) {
        let limit = tree.allocated_handle_limit();
        for raw in self.allocated..limit {
            #[cfg(test)]
            {
                self.scanned_allocations += 1;
            }
            let node = Handle::from_raw(raw);
            if tree.is_live(node)
                && tree.node_type_id(node) == 1
                && tree.namespace_id(node) == 0
                && tree.local_name(node) == Some("base")
            {
                self.candidates.push(node);
            }
        }
        self.allocated = limit;
    }
}

fn document_connected(tree: &Tree, mut node: Handle) -> bool {
    loop {
        if node == tree.root() {
            return true;
        }
        let host = tree.shadow_host(node);
        if tree.node_type_id(node) == 11 && host.is_none() {
            return false;
        }
        let Some(parent) = tree.parent(node).or(host) else {
            return false;
        };
        node = parent;
    }
}

fn light_depth(tree: &Tree, mut node: Handle) -> Option<usize> {
    let mut depth = 0;
    while let Some(parent) = tree.parent(node) {
        if tree.node_type_id(parent) == 11 {
            return None;
        }
        depth += 1;
        node = parent;
    }
    (node == tree.root()).then_some(depth)
}

fn light_order(tree: &Tree, mut left: Handle, mut right: Handle) -> std::cmp::Ordering {
    let original_left = light_depth(tree, left).expect("connected base");
    let original_right = light_depth(tree, right).expect("connected base");
    let mut left_depth = original_left;
    let mut right_depth = original_right;
    while left_depth > right_depth {
        left = tree.parent(left).unwrap();
        left_depth -= 1;
    }
    while right_depth > left_depth {
        right = tree.parent(right).unwrap();
        right_depth -= 1;
    }
    if left == right {
        return original_left.cmp(&original_right);
    }
    while tree.parent(left) != tree.parent(right) {
        left = tree.parent(left).unwrap();
        right = tree.parent(right).unwrap();
    }
    let mut order = None;
    let _ = tree.any_child(tree.parent(left).unwrap(), |node| {
        #[cfg(test)]
        count_work(2);
        if node == left {
            order = Some(std::cmp::Ordering::Less);
        } else if node == right {
            order = Some(std::cmp::Ordering::Greater);
        }
        order.is_some()
    });
    order.expect("distinct connected light-tree branches have a shared parent")
}

fn freeze(fallback: &str, href: &str) -> String {
    let Some(url) = url::Url::parse(fallback)
        .ok()
        .and_then(|base| base.join(href).ok())
    else {
        return "about:blank".to_owned();
    };
    if matches!(url.scheme(), "data" | "javascript") {
        fallback.to_owned()
    } else {
        url.into()
    }
}

pub(super) fn attribute_changed(node: Handle, name: &str) {
    if !matches!(name, "href" | "target") {
        return;
    }
    DOM.with(|dom| {
        if let Some(state) = dom.borrow_mut().as_mut() {
            if state.tree.local_name(node) != Some("base")
                || state.tree.namespace_id(node) != 0
                || light_depth(&state.tree, node).is_none()
                || state.tree.get_attribute(node, name).is_none()
            {
                return;
            }
            let fallback = state.event_handlers.base_url();
            state.document_base.refresh(&state.tree, fallback, true);
        }
    });
}

/// Successful insertion/move steps matter even when the final membership is identical.
pub(super) fn moved(root: Handle) {
    DOM.with(|dom| {
        let mut dom = dom.borrow_mut();
        let Some(state) = dom.as_mut() else {
            return;
        };
        if state.document_base.candidates.is_empty() {
            return;
        }
        let affected = state.document_base.candidates.iter().any(|&base| {
            if !state.tree.is_live(base) || !document_connected(&state.tree, base) {
                return false;
            }
            let mut node = Some(base);
            while let Some(current) = node {
                if current == root {
                    return true;
                }
                node = state
                    .tree
                    .parent(current)
                    .or_else(|| state.tree.shadow_host(current));
            }
            false
        });
        if affected {
            state
                .document_base
                .refresh(&state.tree, state.event_handlers.base_url(), true);
        }
    });
}

pub(super) fn fallback_url() -> String {
    let fallback = DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .and_then(|state| state.document_base.fallback.clone())
    });
    fallback.unwrap_or_else(event_handlers::document_url)
}

pub(super) fn frozen() -> Option<String> {
    DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .and_then(|state| state.document_base.frozen.clone())
    })
}

pub(super) fn set_clone_override(value: String) {
    DOM.with(|dom| {
        if let Some(state) = dom.borrow_mut().as_mut() {
            state.document_base.clone_override = Some(value);
        }
    });
}

pub(super) fn url() -> String {
    let clone_override = DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .and_then(|state| state.document_base.clone_override.clone())
    });
    frozen().or(clone_override).unwrap_or_else(fallback_url)
}
