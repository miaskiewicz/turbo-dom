//! Browser-env's host API for the frame census (#670 wave 5).
//!
//! The REAL V8 binding is turbo-surf's concern: that layer observes its real
//! per-frame renderer processes and calls `Tree::register_frame` /
//! `Tree::update_frame` / `Tree::navigate_frame` / `Tree::remove_frame` as it
//! sees each life-cycle event. Mirroring the modal-dialog pattern, this file
//! gives browser-env and turbo-surf a stable entry point with no V8 types in
//! its public surface, so the integration can land without churning the V8
//! glue and the `test-support` path can drive the same surface from scripted
//! events.
//!
//! The in-repo stub host that scripts those lifecycle events lives at
//! [`turbo_dom_parser::FrameCensusStubHost`]; this module re-exports it for
//! turbo-surf to consume under its own name without reaching into
//! `turbo_dom_parser::rtdom::*` directly.

pub use turbo_dom_parser::{
    FrameCensus, FrameCensusEntry, FrameCensusStubHost, FrameClip, FrameEmbeddingBorder,
    FrameEpoch, FrameEvent, FrameEventOutcome, FrameId, FrameRegistrationError, FrameStatus,
    FrameUpdate, Origin,
};

/// The host API entry points available to a real browser-env embedder.
///
/// Every method is a thin forwarder to the live [`turbo_dom_parser::Tree`] so a V8
/// binding can call the exact same signatures its native dialog bridge does.
/// A real embedder keeps its own frame-identity map (the `frame_identity.rs`
/// private lifetimes); this trait documents what it must plumb through to
/// the census.
pub trait FrameCensusHost {
    /// Register a new frame under `parent`.
    fn register(
        &mut self,
        parent: FrameId,
        owner: turbo_dom_parser::Handle,
        origin: Origin,
    ) -> Result<FrameId, FrameRegistrationError>;

    /// Apply a patch to the given frame.
    fn update(&mut self, id: FrameId, patch: FrameUpdate) -> bool;

    /// Start a navigation.
    fn navigate(&mut self, id: FrameId, new_origin: Origin) -> bool;

    /// Mark the frame removed.
    fn remove(&mut self, id: FrameId) -> bool;
}

/// Direct `&mut Tree` adapter — satisfies [`FrameCensusHost`] by forwarding
/// every call to the Tree's inherent API. The real browser-env binding
/// implements the trait on its own context type (so it can take an isolate
/// scope); this adapter is the cheap path for tests and turbo-surf's
/// scripted/offline paths.
pub struct TreeHost<'a> {
    tree: &'a mut turbo_dom_parser::Tree,
}

impl<'a> TreeHost<'a> {
    #[must_use]
    pub fn new(tree: &'a mut turbo_dom_parser::Tree) -> Self {
        TreeHost { tree }
    }
}

impl<'a> FrameCensusHost for TreeHost<'a> {
    fn register(
        &mut self,
        parent: FrameId,
        owner: turbo_dom_parser::Handle,
        origin: Origin,
    ) -> Result<FrameId, FrameRegistrationError> {
        self.tree.register_frame(parent, owner, origin)
    }

    fn update(&mut self, id: FrameId, patch: FrameUpdate) -> bool {
        self.tree.update_frame(id, patch)
    }

    fn navigate(&mut self, id: FrameId, new_origin: Origin) -> bool {
        self.tree.navigate_frame(id, new_origin)
    }

    fn remove(&mut self, id: FrameId) -> bool {
        self.tree.remove_frame(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbo_dom_parser::Tree;

    #[test]
    fn tree_host_forwards_every_call_to_the_tree() {
        let mut tree = Tree::parse("<iframe id=a></iframe>");
        let a = tree.get_element_by_id("a").unwrap();
        let mut host = TreeHost::new(&mut tree);
        let id = host.register(FrameId::root(), a, Origin::Opaque).unwrap();
        assert_eq!(id, FrameId(1));
        assert!(host.update(
            id,
            FrameUpdate {
                status: Some(FrameStatus::Accessible),
                ..FrameUpdate::default()
            }
        ));
        assert!(host.navigate(
            id,
            Origin::Tuple {
                scheme: "https".into(),
                host: "y.test".into(),
                port: None,
            },
        ));
        assert!(host.remove(id));
        assert_eq!(
            tree.frame_census().entry(id).unwrap().status,
            FrameStatus::Removed
        );
    }

    #[test]
    fn stub_host_reexport_is_callable() {
        let mut tree = Tree::parse("<iframe id=a></iframe>");
        let a = tree.get_element_by_id("a").unwrap();
        let mut stub = FrameCensusStubHost::new();
        let out = stub.apply(
            &mut tree,
            FrameEvent::Register {
                parent: FrameId::root(),
                owner: a,
                origin: Origin::Opaque,
            },
        );
        assert_eq!(out, FrameEventOutcome::Registered(FrameId(1)));
    }
}
