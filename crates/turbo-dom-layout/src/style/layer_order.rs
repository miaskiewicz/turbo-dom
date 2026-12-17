//! Cascade layer order shared by stylesheet and host adapters.

use std::collections::HashMap;

/// Internal layer path, including unique anonymous block identities.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) enum LayerComponent {
    Named(String),
    Anonymous(u64),
}

/// Stable identity of a cascade layer within one origin and tree scope.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct LayerId(usize);

#[derive(Debug, Default)]
struct Node {
    children: Vec<usize>,
}

/// Ordered layer tree. Reopening a named layer preserves its first position.
#[derive(Debug, Default)]
pub struct LayerOrder {
    nodes: Vec<Node>,
    roots: Vec<usize>,
    named: HashMap<(Option<LayerId>, String), LayerId>,
}

impl LayerOrder {
    /// Register a named path relative to `parent`.
    /// Each component must already be a decoded CSS identifier.
    pub fn named(&mut self, parent: Option<LayerId>, path: &[&str]) -> Option<LayerId> {
        if path.is_empty() || path.iter().any(|name| name.is_empty()) {
            return None;
        }
        let mut current = parent;
        for name in path {
            if current.is_some_and(|id| id.0 >= self.nodes.len()) {
                return None;
            }
            let key = (current, (*name).to_owned());
            current = Some(if let Some(&id) = self.named.get(&key) {
                id
            } else {
                let id = self.add(current);
                self.named.insert(key, id);
                id
            });
        }
        current
    }

    /// Register a fresh anonymous layer relative to `parent`.
    pub fn anonymous(&mut self, parent: Option<LayerId>) -> Option<LayerId> {
        if parent.is_some_and(|id| id.0 >= self.nodes.len()) {
            return None;
        }
        Some(self.add(parent))
    }

    fn add(&mut self, parent: Option<LayerId>) -> LayerId {
        let id = self.nodes.len();
        self.nodes.push(Node::default());
        match parent {
            Some(parent) => self.nodes[parent.0].children.push(id),
            None => self.roots.push(id),
        }
        LayerId(id)
    }

    /// Return normal-order positions indexed by layer identity. Unlayered rules
    /// sort after every returned position; important declarations reverse them.
    #[must_use]
    pub fn positions(&self) -> Vec<usize> {
        let mut order = Vec::with_capacity(self.nodes.len());
        let mut pending: Vec<_> = self.roots.iter().rev().map(|&id| (id, false)).collect();
        while let Some((id, expanded)) = pending.pop() {
            if expanded {
                order.push(id);
            } else {
                pending.push((id, true));
                pending.extend(
                    self.nodes[id]
                        .children
                        .iter()
                        .rev()
                        .map(|&child| (child, false)),
                );
            }
        }
        let mut positions = vec![0; self.nodes.len()];
        for (position, id) in order.into_iter().enumerate() {
            positions[id] = position;
        }
        positions
    }
}

impl LayerId {
    /// Look up this identity in a positions vector from the same layer tree.
    #[must_use]
    pub fn position(self, positions: &[usize]) -> Option<usize> {
        positions.get(self.0).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_paths_and_foreign_parents_leave_order_unchanged() {
        let mut other = LayerOrder::default();
        let foreign = other.named(None, &["foreign"]).unwrap();
        let mut layers = LayerOrder::default();
        assert_eq!(layers.named(None, &[]), None);
        assert_eq!(layers.named(None, &["valid", ""]), None);
        assert_eq!(layers.named(Some(foreign), &["child"]), None);
        assert_eq!(layers.anonymous(Some(foreign)), None);
        assert!(layers.positions().is_empty());
        let valid = layers.named(None, &["valid"]).unwrap();
        assert_eq!(valid.position(&layers.positions()), Some(0));
        assert_eq!(foreign.position(&[]), None);
    }

    #[test]
    fn first_appearance_and_nested_implicit_layer_order() {
        let mut layers = LayerOrder::default();
        let a = layers.named(None, &["a"]).unwrap();
        let b = layers.named(None, &["b"]).unwrap();
        let child = layers.named(None, &["a", "child"]).unwrap();
        assert_eq!(layers.named(None, &["a"]), Some(a));
        let anonymous = layers.anonymous(Some(a)).unwrap();
        let positions = layers.positions();
        assert!(child.position(&positions) < anonymous.position(&positions));
        assert!(anonymous.position(&positions) < a.position(&positions));
        assert!(a.position(&positions) < b.position(&positions));
    }

    #[test]
    fn anonymous_layers_do_not_reopen() {
        let mut layers = LayerOrder::default();
        let a = layers.anonymous(None).unwrap();
        let b = layers.anonymous(None).unwrap();
        assert_ne!(a, b);
        let positions = layers.positions();
        assert!(a.position(&positions) < b.position(&positions));
    }
}
