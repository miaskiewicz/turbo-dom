//! A conservative no-pending-work proof for registered read-only Fast API calls.
use super::*;

pub(super) fn clean(scope: &v8::Isolate) -> bool {
    #[cfg(test)]
    if TERMINATE_AT.with(|at| at.get().is_some()) {
        return false;
    }
    if scope.is_execution_terminating()
        || !dom_ownership::read_sweep_clean()
        || !form_checked_state::owners_scanned()
        || html_media::has_pending_steps()
        || custom_elements::has_reaction_frame(scope)
    {
        return false;
    }
    // Read the queues themselves: new mutation producers do not need to remember
    // a separate dirty bit. Include foreign documents before any receiver swap.
    let settled =
        |state: &DomState| !state.ownership_dirty && !state.tree.has_pending_mutation_events();
    DOM.with(|state| state.borrow().as_deref().is_some_and(settled))
        && OTHER_DOMS.with(|states| {
            states.borrow().values().all(|saved| {
                saved.dom.as_deref().is_none_or(|state| {
                    // The owner scan cache names only the current document. A
                    // saved checked radio cannot be certified by that stamp.
                    settled(state) && state.checked_radios.is_empty()
                })
            })
        })
}

/// Shared across the primitive return types and their read closures.
pub(super) fn can_skip_epilogue(
    scope: &v8::Isolate,
    was_clean: bool,
    terminated: bool,
    caught: bool,
) -> bool {
    was_clean && !terminated && !caught && clean(scope)
}
