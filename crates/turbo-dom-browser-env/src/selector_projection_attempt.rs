//! A receipt for one synchronous pseudo projection, never a cross-query cache key.
use super::*;

thread_local! {
    // These two private state machines intentionally retain their public volatile contract.
    // Their selector-visible writes do not move Tree.version or STYLE_STATE_EPOCH.
    static VOLATILE_REVISION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

pub(super) fn volatile_state_changed() {
    VOLATILE_REVISION.with(|revision| revision.set(revision.get() + 1));
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct ProjectionReceipt {
    owner: u64,
    serial: u64,
    version: u64,
    styles: (u64, u64),
    volatile: u64,
}

impl ProjectionReceipt {
    pub(super) fn capture() -> Option<Self> {
        DOM.with(|dom| {
            let dom = dom.borrow();
            let dom = dom.as_ref()?;
            Some(Self {
                owner: DOM_ID.with(std::cell::Cell::get),
                serial: dom.serial,
                version: dom.tree.version,
                styles: host_style_revisions(),
                volatile: VOLATILE_REVISION.with(std::cell::Cell::get),
            })
        })
    }

    pub(super) fn is_current(self) -> bool {
        Self::capture() == Some(self)
    }

    pub(super) fn check(self) -> Option<()> {
        self.is_current().then_some(())
    }
}

pub(super) enum ProjectionOutcome {
    Complete(String),
    Restart,
    Unavailable,
}

/// One attempt's already-reported hook error, rooted across the error event's guest code.
#[derive(Default)]
pub(super) struct ReportedProjectionError(Option<v8::Global<v8::Value>>);

impl ReportedProjectionError {
    pub(super) fn record(&mut self, scope: &v8::PinScope, error: v8::Local<v8::Value>) {
        self.0 = Some(v8::Global::new(scope, error));
    }

    pub(super) fn take(&mut self) -> Option<v8::Global<v8::Value>> {
        self.0.take()
    }
}
