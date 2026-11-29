//! Successful Assembly-only prefixes retain immutable styles, not DOM authority.
use super::{
    fail, native_state::NativeStyleState, style, Context, Limits, PreparedStyles, ResolveInput,
    RouteBudget, StyleInput, Usage, ValidatedMatching,
};
use std::{collections::BTreeSet, mem::size_of};

pub(crate) struct Receipt {
    context: Context,
    limits: Limits,
}
fn bases_equal(left: &[(String, f64)], right: &[(String, f64)]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|((a, x), (b, y))| a == b && x.to_bits() == y.to_bits())
}
fn context_equal(left: &Context, right: &Context, root: bool) -> bool {
    let Context {
        initial_color,
        initial_font_family,
        initial_font_size,
        unit_bases,
        font_size_unit_bases,
        is_root,
    } = left;
    !is_root
        && right.is_root == root
        && initial_color == &right.initial_color
        && initial_font_family == &right.initial_font_family
        && initial_font_size == &right.initial_font_size
        && bases_equal(unit_bases, &right.unit_bases)
        && bases_equal(font_size_unit_bases, &right.font_size_unit_bases)
}
impl Receipt {
    pub(super) fn new(mut context: Context, limits: Limits) -> Self {
        context.is_root = false;
        Self { context, limits }
    }
    pub(super) fn matches(&self, input: &ResolveInput) -> bool {
        self.limits == input.limits
            && !input.targets.is_empty()
            && input.targets.iter().all(|target| {
                context_equal(&self.context, &target.context, target.parent_id.is_none())
            })
    }
    pub(crate) fn bytes(&self) -> usize {
        let c = &self.context;
        let strings = c
            .initial_color
            .len()
            .saturating_add(c.initial_font_family.len())
            .saturating_add(c.initial_font_size.len());
        c.unit_bases.iter().chain(&c.font_size_unit_bases).fold(
            size_of::<Self>().saturating_add(strings),
            |total, (name, _)| {
                total
                    .saturating_add(size_of::<(String, f64)>())
                    .saturating_add(name.len())
            },
        )
    }
}
pub(super) fn covers(state: &NativeStyleState, input: &ResolveInput) -> bool {
    state
        .receipt
        .as_ref()
        .is_some_and(|receipt| receipt.matches(input))
        && input.targets.len() <= state.order().len()
        && input
            .targets
            .iter()
            .zip(state.order().iter())
            .all(|(target, id)| target.id == *id)
}
pub(super) fn validate(
    state: &NativeStyleState,
    prepared: &PreparedStyles,
    input: ResolveInput,
    matching: &ValidatedMatching,
) -> Result<NativeStyleState, String> {
    let limits = input.limits;
    if matching.rows > limits.answer_rows || matching.ids > limits.answer_ids {
        return Err(fail("ResourceLimit"));
    }
    let order = input.targets.iter().map(|target| target.id).collect();
    let mut usage = Usage {
        rows: matching.rows,
        ids: matching.ids,
        ..Usage::default()
    };
    let mut budget = RouteBudget {
        contexts: limits.routing_contexts,
        path_units: limits.path_nodes,
    };
    let mut seen = BTreeSet::new();
    for target in input.targets {
        usage.target(&target, limits)?;
        let id = target.id;
        if seen.contains(&id) {
            return Err(fail("DuplicateTarget"));
        }
        let parent = target
            .parent_id
            .map(|id| {
                seen.contains(&id)
                    .then(|| state.style(id))
                    .flatten()
                    .ok_or_else(|| fail("MissingParent"))
            })
            .transpose()?;
        let computed = state.style(id).expect("covered prefix membership");
        let (_, extra, _) = style(
            target,
            prepared,
            parent,
            limits,
            StyleInput {
                answers: &matching.answers,
                contexts: &matching.contexts,
                route_budget: &mut budget,
            },
            &mut usage,
            |_, _, _, _, _, _, _| {
                #[cfg(test)]
                count(1);
                Ok(computed)
            },
        )?;
        #[cfg(test)]
        assert_eq!(&extra, state.extras(id).expect("covered defaults"));
        #[cfg(not(test))]
        drop(extra);
        seen.insert(id);
    }
    Ok(state.prefix(order).expect("covered ordered prefix"))
}
#[cfg(test)]
thread_local! { static WORK: std::cell::Cell<[usize;4]> = const { std::cell::Cell::new([0;4]) }; }
#[cfg(test)]
pub(crate) fn count(index: usize) {
    WORK.with(|counter| {
        let mut work = counter.get();
        work[index] += 1;
        counter.set(work);
    });
}
#[cfg(test)]
pub(crate) fn take_work() -> [usize; 4] {
    WORK.with(|counter| counter.replace([0; 4]))
}
