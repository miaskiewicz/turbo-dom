//! The document's native hover chain (`:hover`, miaskiewicz/turbo-dom#597).
//!
//! `:hover` is a user-action state the engine cannot discover on its own: a browserless
//! engine has no cursor or pointer device. Only an embedder that routes native pointer
//! movement (turbo-surf's native-mouse foundation) knows which elements are hovered. The
//! embedder supplies the current hit chain — the hovered element and its shadow-including
//! ancestors — with [`Tree::set_hover_chain`], where the selector engine then matches
//! `:hover` consistently in `matches`, `querySelector(All)` and the `getComputedStyle`
//! cascade.
//!
//! A parsed or static document has an empty chain, so `:hover` matches nothing, exactly as
//! Chrome 156 reports before any pointer rests over the page. The host supplies the whole
//! chain (CSS `:hover` matches every element from the target up to the root), so turbo-dom
//! only stores and matches it; it never derives ancestors, drives a cursor or plans motion.
use super::{Handle, NodeType, Tree};

impl Tree {
    /// The native hover chain: the hovered element and its (shadow-including) ancestors as
    /// reported by the embedder. Empty unless a host committed one.
    #[must_use]
    pub fn hover_chain(&self) -> &[Handle] {
        &self.hover_chain
    }

    /// `:hover`: is `h` in the committed hover chain? A removed element ceases matching even
    /// before the host reconciles the next chain, because the chain entry is no longer
    /// shadow-including connected to the document root — Chrome drops a disconnected element
    /// from `:hover`.
    #[must_use]
    pub fn is_hover(&self, h: Handle) -> bool {
        self.hover_chain.contains(&h) && self.hover_chain_connected(h)
    }

    /// Whether `h` is still shadow-including connected to the document root. Mirrors the
    /// binding's connectivity walk (parent, else shadow host, up to the root).
    fn hover_chain_connected(&self, h: Handle) -> bool {
        let root = self.root();
        let mut cur = Some(h);
        while let Some(c) = cur {
            if c == root {
                return true;
            }
            cur = self.parent(c).or_else(|| self.shadow_host(c));
        }
        false
    }

    /// Commit the native hover chain (any order; matching is membership-based). Returns
    /// whether it changed; a change bumps the tree version so cached selector results and
    /// computed styles see it, and an identical chain avoids needless invalidation. Entries
    /// that are not live elements are dropped, so a stale or non-element handle can never
    /// enter the committed chain. Commit either replaces the whole chain or, on no change,
    /// leaves it untouched — it is never left partially committed.
    pub fn set_hover_chain(&mut self, chain: &[Handle]) -> bool {
        let mut committed: Vec<Handle> = Vec::with_capacity(chain.len());
        for &h in chain {
            if self.is_live(h) && self.node_type(h) == NodeType::Element && !committed.contains(&h)
            {
                committed.push(h);
            }
        }
        if committed == self.hover_chain {
            return false;
        }
        self.hover_chain = committed;
        self.bump();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(tree: &Tree, selector: &str) -> Vec<String> {
        tree.query_selector_all(selector)
            .iter()
            .map(|&h| tree.get_attribute(h, "id").unwrap_or_default().to_string())
            .collect()
    }

    #[test]
    fn hover_pseudo_follows_the_committed_chain() {
        let mut tree = Tree::parse("<div id=a><p id=b>b</p><span id=c></span></div><i id=d></i>");
        let (a, b, c) = (
            tree.get_element_by_id("a").unwrap(),
            tree.get_element_by_id("b").unwrap(),
            tree.get_element_by_id("c").unwrap(),
        );
        assert_eq!(ids(&tree, ":hover").len(), 0);
        let version = tree.version;
        // Hovering `b` makes `b` and its ancestor `a` match, not the siblings.
        assert!(tree.set_hover_chain(&[b, a]));
        assert!(tree.version > version);
        assert!(!tree.set_hover_chain(&[b, a]), "identical chain, no change");
        assert_eq!(ids(&tree, ":hover"), ["a", "b"]);
        assert_eq!(ids(&tree, ":HOVER"), ["a", "b"]);
        assert!(tree.is_hover(a) && tree.is_hover(b));
        assert!(!tree.is_hover(c));
        assert_eq!(ids(&tree, "div:hover > p:hover"), ["b"]);
        assert_eq!(ids(&tree, "span:hover"), Vec::<String>::new());
        // An explicit empty chain clears the state.
        assert!(tree.set_hover_chain(&[]));
        assert_eq!(ids(&tree, ":hover").len(), 0);
        assert!(!tree.is_hover(a));
    }

    #[test]
    fn hover_drops_non_elements_and_dead_handles() {
        let mut tree = Tree::parse("<div id=a><p id=b>b</p></div>");
        let (a, b) = (
            tree.get_element_by_id("a").unwrap(),
            tree.get_element_by_id("b").unwrap(),
        );
        let text = tree.first_child(b).unwrap();
        assert!(tree.set_hover_chain(&[text, a]));
        assert_eq!(tree.hover_chain(), &[a]);
        // Removing a hovered element makes it cease matching before the next reconcile.
        assert!(tree.set_hover_chain(&[b, a]));
        tree.remove_child(a, b);
        assert!(!tree.is_hover(b));
        assert!(tree.is_hover(a));
    }

    #[test]
    fn hover_matches_across_shadow_trees() {
        let mut tree = Tree::parse("<div id=host></div>");
        let host = tree.get_element_by_id("host").unwrap();
        let root = tree.attach_shadow(host);
        let inner = tree.create_element("div");
        tree.append_child(root, inner);
        // Surf supplies the shadow-including chain: the inner element and its host.
        assert!(tree.set_hover_chain(&[inner, host]));
        assert!(tree.matches(inner, ":hover"));
        assert!(tree.matches(host, ":hover"));
        // The document query never reaches the shadow tree, but the host still matches.
        assert_eq!(ids(&tree, ":hover"), ["host"]);
    }
}
