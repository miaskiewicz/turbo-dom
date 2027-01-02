//! An in-repo stub host for the frame census API
//! (miaskiewicz/turbo-dom#670 wave 5: frame-aware layer + visibility).
//!
//! A real embedder (turbo-dom-browser-env's native-side bridge, or
//! turbo-surf's real multi-process host) calls [`Tree::register_frame`] /
//! [`Tree::update_frame`] / [`Tree::navigate_frame`] / [`Tree::remove_frame`]
//! as it observes the underlying host. For tests, documentation and bounded
//! prototypes, this stub drives the same API from a scripted sequence of
//! host events: register, commit, navigate, scroll, detach, remove. It is
//! the stand-in a layout / paint / selector test uses to exercise the whole
//! census surface without a real browser process.
//!
//! The stub owns no network, no script, no renderer: it accepts whatever
//! the test tells it is "the latest observation" and forwards that to the
//! [`Tree`]. The target [`Tree`] is unaware of it; two stubs cannot
//! contradict each other because the Tree is the single source of truth.
use super::{
    FrameClip, FrameEmbeddingBorder, FrameId, FrameRegistrationError, FrameStatus, FrameUpdate,
    Handle,
};
use super::{Origin, Tree};

/// A scripted host observation.
#[derive(Debug, Clone, PartialEq)]
pub enum FrameEvent {
    /// A new frame owned by `owner` under `parent` was discovered, with an
    /// initial `origin` (may differ from the final committed origin).
    Register {
        parent: FrameId,
        owner: Handle,
        origin: Origin,
    },
    /// The frame finished its initial navigation and became accessible at
    /// the given root-space `transform`, `scroll_offset`, `viewport_size`
    /// and ancestor `clip_chain`.
    Commit {
        id: FrameId,
        transform: [f64; 6],
        scroll_offset: [f64; 2],
        viewport_size: [f64; 2],
        clip_chain: Vec<FrameClip>,
    },
    /// A navigation started on an already-known frame to `new_origin`.
    Navigate { id: FrameId, new_origin: Origin },
    /// The host reported a scroll update on an accessible frame.
    Scroll { id: FrameId, offset: [f64; 2] },
    /// The frame was cross-origin with its parent at commit time.
    CrossOrigin { id: FrameId },
    /// The frame was removed from the DOM but a host reference is still
    /// alive. A later [`FrameEvent::Remove`] completes the teardown.
    Detach { id: FrameId },
    /// The frame was fully torn down.
    Remove { id: FrameId },
    /// The host reported the iframe's local embedding in the parent frame:
    /// its border-box rect (`[x, y, width, height]` in parent content
    /// coords), its own CSS transform (identity if `None`) and its border
    /// (widths + corner radii). These feed [`Tree::derive_frame_geometry`]
    /// to compose the cross-frame transform / clip chain.
    LocalEmbedding {
        id: FrameId,
        rect: [f64; 4],
        transform: Option<[f64; 6]>,
        border: Option<FrameEmbeddingBorder>,
    },
    /// The host requested a derivation pass over the whole frame tree.
    Derive,
}

/// The outcome of a scripted host event. Every variant carries enough
/// detail for a test to assert what the stub observed; unknown ids and
/// no-op events return a dedicated variant rather than panicking.
#[derive(Debug, Clone, PartialEq)]
pub enum FrameEventOutcome {
    Registered(FrameId),
    RegistrationRejected(FrameRegistrationError),
    Applied,
    Ignored,
}

/// An in-repo scripted host that drives [`Tree`]'s frame census API.
#[derive(Debug, Default)]
pub struct FrameCensusStubHost;

impl FrameCensusStubHost {
    /// A fresh stub host.
    #[must_use]
    pub fn new() -> Self {
        FrameCensusStubHost
    }

    /// Apply one scripted observation to `tree`.
    pub fn apply(&mut self, tree: &mut Tree, event: FrameEvent) -> FrameEventOutcome {
        match event {
            FrameEvent::Register {
                parent,
                owner,
                origin,
            } => match tree.register_frame(parent, owner, origin) {
                Ok(id) => FrameEventOutcome::Registered(id),
                Err(e) => FrameEventOutcome::RegistrationRejected(e),
            },
            FrameEvent::Commit {
                id,
                transform,
                scroll_offset,
                viewport_size,
                clip_chain,
            } => apply_update(
                tree,
                id,
                FrameUpdate {
                    status: Some(FrameStatus::Accessible),
                    transform_from_root: Some(Some(transform)),
                    scroll_offset: Some(Some(scroll_offset)),
                    content_viewport_size: Some(Some(viewport_size)),
                    clip_chain: Some(clip_chain),
                    ..FrameUpdate::default()
                },
            ),
            FrameEvent::Navigate { id, new_origin } => {
                if tree.navigate_frame(id, new_origin) {
                    FrameEventOutcome::Applied
                } else {
                    FrameEventOutcome::Ignored
                }
            }
            FrameEvent::Scroll { id, offset } => apply_update(
                tree,
                id,
                FrameUpdate {
                    scroll_offset: Some(Some(offset)),
                    ..FrameUpdate::default()
                },
            ),
            FrameEvent::CrossOrigin { id } => apply_update(
                tree,
                id,
                FrameUpdate {
                    status: Some(FrameStatus::CrossOrigin),
                    ..FrameUpdate::default()
                },
            ),
            FrameEvent::Detach { id } => apply_update(
                tree,
                id,
                FrameUpdate {
                    status: Some(FrameStatus::Detached),
                    ..FrameUpdate::default()
                },
            ),
            FrameEvent::Remove { id } => {
                if tree.remove_frame(id) {
                    FrameEventOutcome::Applied
                } else {
                    FrameEventOutcome::Ignored
                }
            }
            FrameEvent::LocalEmbedding {
                id,
                rect,
                transform,
                border,
            } => apply_update(
                tree,
                id,
                FrameUpdate {
                    local_embedding_rect: Some(Some(rect)),
                    local_transform: Some(transform),
                    embedding_border: Some(border),
                    ..FrameUpdate::default()
                },
            ),
            FrameEvent::Derive => {
                if tree.derive_frame_geometry() {
                    FrameEventOutcome::Applied
                } else {
                    FrameEventOutcome::Ignored
                }
            }
        }
    }

    /// Apply a whole script in order. Returns one outcome per event.
    pub fn run(&mut self, tree: &mut Tree, script: Vec<FrameEvent>) -> Vec<FrameEventOutcome> {
        script.into_iter().map(|e| self.apply(tree, e)).collect()
    }
}

fn apply_update(tree: &mut Tree, id: FrameId, patch: FrameUpdate) -> FrameEventOutcome {
    if tree.update_frame(id, patch) {
        FrameEventOutcome::Applied
    } else {
        FrameEventOutcome::Ignored
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tree() -> (Tree, Handle, Handle) {
        let tree = Tree::parse("<iframe id=a></iframe><iframe id=b></iframe>");
        let a = tree.get_element_by_id("a").unwrap();
        let b = tree.get_element_by_id("b").unwrap();
        (tree, a, b)
    }

    #[test]
    fn scripted_lifecycle_exercises_every_branch() {
        let (mut tree, a, b) = sample_tree();
        let mut host = FrameCensusStubHost::new();
        let outcomes = host.run(
            &mut tree,
            vec![
                FrameEvent::Register {
                    parent: FrameId::root(),
                    owner: a,
                    origin: Origin::Opaque,
                },
                FrameEvent::Commit {
                    id: FrameId(1),
                    transform: [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
                    scroll_offset: [0.0, 0.0],
                    viewport_size: [300.0, 200.0],
                    clip_chain: vec![FrameClip {
                        rect: [0.0, 0.0, 300.0, 200.0],
                        from_scroll: false,
                        radii: [[0.0, 0.0]; 4],
                    }],
                },
                FrameEvent::Scroll {
                    id: FrameId(1),
                    offset: [0.0, 40.0],
                },
                FrameEvent::Register {
                    parent: FrameId(1),
                    owner: b,
                    origin: Origin::Tuple {
                        scheme: "https".into(),
                        host: "x.test".into(),
                        port: None,
                    },
                },
                FrameEvent::CrossOrigin { id: FrameId(2) },
                FrameEvent::Navigate {
                    id: FrameId(1),
                    new_origin: Origin::Tuple {
                        scheme: "https".into(),
                        host: "y.test".into(),
                        port: None,
                    },
                },
                FrameEvent::Detach { id: FrameId(1) },
                FrameEvent::Remove { id: FrameId(1) },
            ],
        );
        assert_eq!(outcomes[0], FrameEventOutcome::Registered(FrameId(1)));
        assert_eq!(outcomes[1], FrameEventOutcome::Applied);
        assert_eq!(outcomes[2], FrameEventOutcome::Applied);
        assert_eq!(outcomes[3], FrameEventOutcome::Registered(FrameId(2)));
        assert_eq!(outcomes[4], FrameEventOutcome::Applied);
        assert_eq!(outcomes[5], FrameEventOutcome::Applied);
        assert_eq!(outcomes[6], FrameEventOutcome::Applied);
        assert_eq!(outcomes[7], FrameEventOutcome::Applied);
        assert_eq!(
            tree.frame_census().entry(FrameId(1)).unwrap().status,
            FrameStatus::Removed
        );
        assert_eq!(
            tree.frame_census().entry(FrameId(2)).unwrap().status,
            FrameStatus::CrossOrigin
        );
    }

    #[test]
    fn rejected_registration_and_ignored_updates_are_reported() {
        let (mut tree, a, _b) = sample_tree();
        let mut host = FrameCensusStubHost::new();
        // Bind owner `a` once, then try again: second register is rejected.
        host.apply(
            &mut tree,
            FrameEvent::Register {
                parent: FrameId::root(),
                owner: a,
                origin: Origin::Opaque,
            },
        );
        assert_eq!(
            host.apply(
                &mut tree,
                FrameEvent::Register {
                    parent: FrameId::root(),
                    owner: a,
                    origin: Origin::Opaque
                }
            ),
            FrameEventOutcome::RegistrationRejected(FrameRegistrationError::OwnerAlreadyBound)
        );
        // Scroll / navigate / remove on an unknown id are ignored, not errors.
        assert_eq!(
            host.apply(
                &mut tree,
                FrameEvent::Scroll {
                    id: FrameId(42),
                    offset: [1.0, 2.0]
                }
            ),
            FrameEventOutcome::Ignored
        );
        assert_eq!(
            host.apply(
                &mut tree,
                FrameEvent::Navigate {
                    id: FrameId(42),
                    new_origin: Origin::Opaque
                }
            ),
            FrameEventOutcome::Ignored
        );
        assert_eq!(
            host.apply(&mut tree, FrameEvent::Remove { id: FrameId(42) }),
            FrameEventOutcome::Ignored
        );
    }

    #[test]
    fn scripted_local_embedding_and_derive_compose_transform() {
        let (mut tree, a, b) = sample_tree();
        let mut host = FrameCensusStubHost::new();
        let outcomes = host.run(
            &mut tree,
            vec![
                FrameEvent::Register {
                    parent: FrameId::root(),
                    owner: a,
                    origin: Origin::Opaque,
                },
                FrameEvent::LocalEmbedding {
                    id: FrameId(1),
                    rect: [10.0, 20.0, 400.0, 300.0],
                    transform: None,
                    border: Some(FrameEmbeddingBorder {
                        widths: [4.0, 4.0, 4.0, 4.0],
                        radii: [[0.0, 0.0]; 4],
                    }),
                },
                FrameEvent::Register {
                    parent: FrameId(1),
                    owner: b,
                    origin: Origin::Opaque,
                },
                FrameEvent::LocalEmbedding {
                    id: FrameId(2),
                    rect: [8.0, 12.0, 100.0, 50.0],
                    transform: None,
                    border: None,
                },
                FrameEvent::Derive,
            ],
        );
        assert_eq!(outcomes[0], FrameEventOutcome::Registered(FrameId(1)));
        assert_eq!(outcomes[1], FrameEventOutcome::Applied);
        assert_eq!(outcomes[2], FrameEventOutcome::Registered(FrameId(2)));
        assert_eq!(outcomes[3], FrameEventOutcome::Applied);
        assert_eq!(outcomes[4], FrameEventOutcome::Applied);
        let inner = tree.frame_census().entry(FrameId(2)).unwrap().clone();
        // Content origin: outer at (10, 20) + border (4, 4) = (14, 24), plus
        // inner at (8, 12) = (22, 36).
        assert_eq!(inner.root_viewport_coord, Some([22.0, 36.0]));
        // Second Derive without any state change is Ignored.
        assert_eq!(
            host.apply(&mut tree, FrameEvent::Derive),
            FrameEventOutcome::Ignored
        );
    }

    #[test]
    fn default_host_builds_a_root_only_census() {
        let (mut tree, a, _b) = sample_tree();
        let mut host = FrameCensusStubHost;
        assert_eq!(tree.frame_census().entries.len(), 1);
        assert_eq!(tree.frame_census().document_epoch.0, 0);
        // The unit-struct `FrameCensusStubHost` is driveable without `new`.
        assert_eq!(
            host.apply(
                &mut tree,
                FrameEvent::Register {
                    parent: FrameId::root(),
                    owner: a,
                    origin: Origin::Opaque,
                },
            ),
            FrameEventOutcome::Registered(FrameId(1))
        );
    }
}
