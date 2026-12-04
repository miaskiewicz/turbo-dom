//! Bulk ABI transport owns primitive facts and results, never JavaScript DOM nodes.
use crate::css_backend::ComputationPolicy;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use turbo_dom_core::rtdom::computed_css::{
    computed_values::{ValueContext, ValueLimits},
    container::{
        parse_container_context, ContainerAncestor, ContainerContext, ContainerMeasurements,
        PartialContentSize,
    },
    custom_cascade::CustomCascadeLimits,
    facts::{AnswerDomain, MechanicalAnswer},
    inline_style::InlineLimits,
    preferences::renderer_initial_preferences,
    prepared::PreparedStyles,
    properties::InitialContext,
    resolve::{
        compute_style, compute_style_with_context_answers, ComputedStyle, ResolveLimits,
        TargetContext,
    },
    rule_matches::{
        ContainerMatchContext, ContextAnswers, ContextSelectorAnswers, SelectorAnswers, TargetFacts,
    },
    selector_policy::GeneratedPseudo,
    shadow_routes::{AssignedSlot, ContextRoot, RouteBudget, RouteFacts, ValidatedRouteFacts},
    target_scope::{Boundary, BoundaryAnswers, ContextBoundaryAnswers},
    CssText,
};

use turbo_dom_core::rtdom::css_shorthand::LengthContext;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    abi_version: u32,
    targets: Vec<Target>,
    #[serde(default)]
    context_roots: Vec<ContextRow>,
    domains: Vec<DomainRow>,
    selector_answers: Vec<SelectorRow>,
    scope_answers: Vec<BoundaryRow>,
    #[serde(default)]
    context_answers: Option<ContextAnswerRows>,
    limits: Limits,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Matching {
    #[serde(default)]
    context_roots: Vec<ContextRow>,
    domains: Vec<DomainRow>,
    selector_answers: Vec<SelectorRow>,
    scope_answers: Vec<BoundaryRow>,
    #[serde(default)]
    context_answers: Option<ContextAnswerRows>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ResolveInput<C = Context> {
    abi_version: u32,
    targets: Vec<Target<C>>,
    limits: Limits,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Target<C = Context> {
    id: u32,
    subject_id: Option<u32>,
    parent_id: Option<u32>,
    path: Vec<u32>,
    implicit_scope_root: u32,
    tree_scope: u32,
    scope_depth: u32,
    pseudo: Option<String>,
    inline: Option<Vec<u16>>,
    context: C,
    host_of: Option<u32>,
    assigned_slot: Option<SlotRow>,
    container_ancestors: Option<Vec<ContainerRow>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ContextRow {
    tree_scope: u32,
    root: u32,
    host: Option<u32>,
    parent_tree_scope: Option<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SlotRow {
    slot: u32,
    tree_scope: u32,
    path: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ContainerRow {
    id: u64,
    container_name: Option<Vec<u16>>,
    container_type: Option<Vec<u16>>,
    writing_mode: Option<Vec<u16>>,
    unit_bases: Vec<(String, f64)>,
    width_px: Option<f64>,
    height_px: Option<f64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DomainRow {
    id: u32,
    node_ids: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SelectorRow {
    selector_id: usize,
    item_id: usize,
    root_id: Option<u32>,
    domain_id: u32,
    matches: Vec<u32>,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum BoundaryKind {
    Start,
    End,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BoundaryRow {
    group_id: usize,
    boundary: BoundaryKind,
    root_id: u32,
    domain_id: u32,
    matches: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ContextAnswerRows {
    selector_answers: Vec<ContextSelectorRow>,
    scope_answers: Vec<ContextBoundaryRow>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ContextSelectorRow {
    tree_scope: u32,
    selector_id: usize,
    item_id: usize,
    root_id: Option<u32>,
    domain_id: u32,
    matches: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ContextBoundaryRow {
    tree_scope: u32,
    group_id: usize,
    boundary: BoundaryKind,
    root_id: u32,
    domain_id: u32,
    matches: Vec<u32>,
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Context {
    initial_color: String,
    initial_font_family: String,
    initial_font_size: String,
    unit_bases: Vec<(String, f64)>,
    font_size_unit_bases: Vec<(String, f64)>,
    is_root: bool,
}
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Limits {
    targets: usize,
    answer_rows: usize,
    answer_ids: usize,
    path_nodes: usize,
    input_units: usize,
    retained_result_units: usize,
    matching_decisions: usize,
    #[serde(default)]
    routing_contexts: usize,
    inline_declarations: usize,
    inline_properties: usize,
    custom_rollbacks: usize,
    value_retained_units: usize,
    computation: ComputationPolicy,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResultRow {
    id: u32,
    values: BTreeMap<String, Vec<u16>>,
    renderer_values: BTreeMap<String, Vec<u16>>,
    public_keys: Vec<String>,
    declared_text_decoration: Option<DeclaredDecoration>,
    custom: BTreeMap<String, Vec<u16>>,
    font_size_px: f64,
    root_font_size_px: f64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeclaredDecoration {
    value: Vec<u16>,
    origin: &'static str,
    important: bool,
    inline: bool,
    order: (usize, usize),
}
pub(crate) fn origin_name(
    origin: turbo_dom_core::rtdom::computed_css::prepared::CascadeOrigin,
) -> &'static str {
    use turbo_dom_core::rtdom::computed_css::prepared::CascadeOrigin;
    match origin {
        CascadeOrigin::UserAgent => "user-agent",
        CascadeOrigin::User => "user",
        CascadeOrigin::Author => "author",
    }
}
fn fail(reason: &str) -> String {
    format!("CSSBackendResolve:{reason}")
}
fn add(total: &mut usize, count: usize, maximum: usize) -> Result<(), String> {
    *total = total
        .checked_add(count)
        .filter(|sum| *sum <= maximum)
        .ok_or_else(|| fail("ResourceLimit"))?;
    Ok(())
}
#[derive(Default)]
struct Usage {
    rows: usize,
    ids: usize,
    paths: usize,
    input: usize,
    output: usize,
}
impl Usage {
    fn target(&mut self, target: &Target, limits: Limits) -> Result<(), String> {
        add(&mut self.paths, target.path.len(), limits.path_nodes)?;
        self.containers(target.container_ancestors.as_deref().unwrap_or(&[]), limits)?;
        self.context(&target.context, target.inline.as_deref(), limits)
    }
    fn containers(&mut self, rows: &[ContainerRow], limits: Limits) -> Result<(), String> {
        add(&mut self.paths, rows.len(), limits.path_nodes)?;
        for row in rows {
            for value in [&row.container_name, &row.container_type, &row.writing_mode]
                .into_iter()
                .flatten()
            {
                add(&mut self.input, value.len(), limits.input_units)?;
            }
            for (name, _) in &row.unit_bases {
                add(
                    &mut self.input,
                    name.encode_utf16().count(),
                    limits.input_units,
                )?;
            }
        }
        Ok(())
    }
    fn context(
        &mut self,
        context: &Context,
        inline: Option<&[u16]>,
        limits: Limits,
    ) -> Result<(), String> {
        if let Some(inline) = inline {
            add(&mut self.input, inline.len(), limits.input_units)?;
        }
        for text in [
            &context.initial_color,
            &context.initial_font_family,
            &context.initial_font_size,
        ] {
            add(
                &mut self.input,
                text.encode_utf16().count(),
                limits.input_units,
            )?;
        }
        for (name, _) in context
            .unit_bases
            .iter()
            .chain(&context.font_size_unit_bases)
        {
            add(
                &mut self.input,
                name.encode_utf16().count(),
                limits.input_units,
            )?;
        }
        Ok(())
    }
    fn row_counts(&mut self, request: &Matching, limits: Limits) -> Result<(), String> {
        add(&mut self.rows, request.domains.len(), limits.answer_rows)?;
        add(
            &mut self.rows,
            request.selector_answers.len(),
            limits.answer_rows,
        )?;
        add(
            &mut self.rows,
            request.scope_answers.len(),
            limits.answer_rows,
        )?;
        if let Some(context) = &request.context_answers {
            add(
                &mut self.rows,
                context.selector_answers.len(),
                limits.answer_rows,
            )?;
            add(
                &mut self.rows,
                context.scope_answers.len(),
                limits.answer_rows,
            )?;
        }
        Ok(())
    }
    fn common(&mut self, request: &Matching, limits: Limits) -> Result<(), String> {
        self.row_counts(request, limits)?;
        for domain in &request.domains {
            add(&mut self.ids, domain.node_ids.len(), limits.answer_ids)?;
        }
        for row in &request.selector_answers {
            add(&mut self.ids, row.matches.len(), limits.answer_ids)?;
        }
        for row in &request.scope_answers {
            add(&mut self.ids, row.matches.len(), limits.answer_ids)?;
        }
        self.context_ids(request.context_answers.as_ref(), limits)
    }
    fn context_ids(
        &mut self,
        context: Option<&ContextAnswerRows>,
        limits: Limits,
    ) -> Result<(), String> {
        if let Some(context) = context {
            for row in &context.selector_answers {
                add(&mut self.ids, row.matches.len(), limits.answer_ids)?;
            }
            for row in &context.scope_answers {
                add(&mut self.ids, row.matches.len(), limits.answer_ids)?;
            }
        }
        Ok(())
    }
    fn ordinary_result(&mut self, style: &ComputedStyle, limits: Limits) -> Result<(), String> {
        for (name, value) in style.values.values.iter().chain(style.custom.as_map()) {
            add(
                &mut self.output,
                name.encode_utf16().count(),
                limits.retained_result_units,
            )?;
            add(
                &mut self.output,
                value.as_units().len(),
                limits.retained_result_units,
            )?;
        }
        Ok(())
    }
    fn public_result(&mut self, style: &ComputedStyle, limits: Limits) -> Result<(), String> {
        for name in &style.public_keys {
            add(
                &mut self.output,
                name.encode_utf16().count(),
                limits.retained_result_units,
            )?;
            if let Some(value) = style.values.values.get(name) {
                add(
                    &mut self.output,
                    name.encode_utf16().count(),
                    limits.retained_result_units,
                )?;
                add(
                    &mut self.output,
                    value.as_units().len(),
                    limits.retained_result_units,
                )?;
            }
        }

        Ok(())
    }
    fn result(&mut self, style: &ComputedStyle, limits: Limits) -> Result<(), String> {
        self.ordinary_result(style, limits)?;
        self.public_result(style, limits)?;
        if let Some(marker) = &style.declared_text_decoration {
            add(
                &mut self.output,
                marker.value.as_units().len(),
                limits.retained_result_units,
            )?;
            add(
                &mut self.output,
                origin_name(marker.origin).len(),
                limits.retained_result_units,
            )?;
        }
        Ok(())
    }
}
type Domains = BTreeMap<u32, Arc<AnswerDomain>>;
fn domains(rows: Vec<DomainRow>) -> Result<Domains, String> {
    let mut domains = BTreeMap::new();
    for row in rows {
        let domain = AnswerDomain::new(row.node_ids)
            .map_err(|error| format!("CSSBackendFacts:{error:?}"))?;
        if domains.insert(row.id, domain).is_some() {
            return Err(fail("DuplicateDomain"));
        }
    }
    Ok(domains)
}
fn answer(domains: &Domains, id: u32, matches: Vec<u32>) -> Result<MechanicalAnswer, String> {
    let domain = domains.get(&id).ok_or_else(|| fail("MissingDomain"))?;
    MechanicalAnswer::new(domain.clone(), matches)
        .map_err(|error| format!("CSSBackendFacts:{error:?}"))
}
fn selector_answers(rows: Vec<SelectorRow>, domains: &Domains) -> Result<SelectorAnswers, String> {
    let mut answers = BTreeMap::new();
    for row in rows {
        let value = answer(domains, row.domain_id, row.matches)?;
        if answers
            .insert((row.selector_id, row.item_id, row.root_id), value)
            .is_some()
        {
            return Err(fail("DuplicateSelectorAnswer"));
        }
    }
    Ok(answers)
}
fn boundary_answers(rows: Vec<BoundaryRow>, domains: &Domains) -> Result<BoundaryAnswers, String> {
    let mut answers = BTreeMap::new();
    for row in rows {
        let boundary = match row.boundary {
            BoundaryKind::Start => Boundary::Start,
            BoundaryKind::End => Boundary::End,
        };
        let value = answer(domains, row.domain_id, row.matches)?;
        if answers
            .insert((row.group_id, boundary, row.root_id), value)
            .is_some()
        {
            return Err(fail("DuplicateScopeAnswer"));
        }
    }
    Ok(answers)
}
#[derive(Default)]
struct LegacyAnswers {
    selectors: SelectorAnswers,
    boundaries: BoundaryAnswers,
}
struct OwnedContextAnswers {
    selectors: ContextSelectorAnswers,
    boundaries: ContextBoundaryAnswers,
}
enum AnswerMaps {
    Legacy(LegacyAnswers),
    Context(OwnedContextAnswers),
}
fn ensure_answer_context(
    scope: u32,
    allowed: &std::collections::BTreeSet<u32>,
) -> Result<(), String> {
    if allowed.contains(&scope) {
        Ok(())
    } else {
        Err(fail("UnknownAnswerContext"))
    }
}
fn contextual_selectors(
    rows: Vec<ContextSelectorRow>,
    domains: &Domains,
    allowed: &std::collections::BTreeSet<u32>,
) -> Result<ContextSelectorAnswers, String> {
    let mut answers = BTreeMap::new();
    for row in rows {
        ensure_answer_context(row.tree_scope, allowed)?;
        let value = answer(domains, row.domain_id, row.matches)?;
        if answers
            .insert(
                (row.tree_scope, row.selector_id, row.item_id, row.root_id),
                value,
            )
            .is_some()
        {
            return Err(fail("DuplicateContextSelectorAnswer"));
        }
    }
    Ok(answers)
}
fn contextual_boundaries(
    rows: Vec<ContextBoundaryRow>,
    domains: &Domains,
    allowed: &std::collections::BTreeSet<u32>,
) -> Result<ContextBoundaryAnswers, String> {
    let mut answers = BTreeMap::new();
    for row in rows {
        ensure_answer_context(row.tree_scope, allowed)?;
        let edge = match row.boundary {
            BoundaryKind::Start => Boundary::Start,
            BoundaryKind::End => Boundary::End,
        };
        let value = answer(domains, row.domain_id, row.matches)?;
        if answers
            .insert((row.tree_scope, row.group_id, edge, row.root_id), value)
            .is_some()
        {
            return Err(fail("DuplicateContextScopeAnswer"));
        }
    }
    Ok(answers)
}
fn answer_maps(
    contexts: &[ContextRow],
    selectors: Vec<SelectorRow>,
    boundaries: Vec<BoundaryRow>,
    contextual: Option<ContextAnswerRows>,
    domains: &Domains,
) -> Result<AnswerMaps, String> {
    let Some(contextual) = contextual else {
        return Ok(AnswerMaps::Legacy(LegacyAnswers {
            selectors: selector_answers(selectors, domains)?,
            boundaries: boundary_answers(boundaries, domains)?,
        }));
    };
    if !selectors.is_empty() || !boundaries.is_empty() {
        return Err(fail("MixedAnswerModes"));
    }
    // Prepared rules omit inactive/disabled uses. Declared contexts are validated
    // by the existing per-target route constructor; Core consumes only exact keys.
    let allowed = contexts.iter().map(|context| context.tree_scope).collect();
    Ok(AnswerMaps::Context(OwnedContextAnswers {
        selectors: contextual_selectors(contextual.selector_answers, domains, &allowed)?,
        boundaries: contextual_boundaries(contextual.scope_answers, domains, &allowed)?,
    }))
}
fn routes<'a>(
    target: &'a Target,
    contexts: &'a [ContextRoot],
    budget: &mut RouteBudget,
) -> Result<Option<ValidatedRouteFacts<'a>>, String> {
    #[cfg(test)]
    prefix::count(2);
    if contexts.is_empty() {
        if target.host_of.is_some() || target.assigned_slot.is_some() {
            return Err(fail("MissingRouteContext"));
        }
        return Ok(None);
    }
    let requested_pseudo = match target.pseudo.as_deref() {
        None => None,
        Some("before") => Some(GeneratedPseudo::Before),
        Some("after") => Some(GeneratedPseudo::After),
        Some(_) => return Err(fail("UnsupportedRoutePseudo")),
    };
    let facts = RouteFacts {
        target: target.subject_id.unwrap_or(target.id),
        own_tree_scope: target.tree_scope,
        own_path: &target.path,
        host_of: target.host_of,
        assigned_slot: target.assigned_slot.as_ref().map(|slot| AssignedSlot {
            slot: slot.slot,
            tree_scope: slot.tree_scope,
            path: &slot.path,
        }),
        context_roots: contexts,
        requested_pseudo,
    };
    ValidatedRouteFacts::new(&facts, budget)
        .map(Some)
        .map_err(|error| format!("CSSBackendResolve:Route:{error:?}"))
}
fn container_property(value: Option<&[u16]>, name: &str) -> Result<CssText, String> {
    value
        .map(|units| CssText::from_units(units.to_vec()))
        .or_else(|| turbo_dom_core::rtdom::computed_css::properties::context_free_initial(name))
        .ok_or_else(|| format!("CSSBackendResolve:RequiresInitial({name})"))
}
fn container_contexts(
    rows: &[ContainerRow],
    limits: turbo_dom_core::rtdom::computed_css::ComputationLimits,
) -> Result<Vec<ContainerContext>, String> {
    let mut ids = std::collections::BTreeSet::new();
    rows.iter()
        .map(|row| {
            if !ids.insert(row.id) {
                return Err(fail("DuplicateContainerAncestor"));
            }
            parse_container_context(
                &container_property(row.container_name.as_deref(), "container-name")?,
                &container_property(row.container_type.as_deref(), "container-type")?,
                &container_property(row.writing_mode.as_deref(), "writing-mode")?,
                limits,
            )
            .map_err(|error| format!("CSSBackendResolve:ContainerContext:{error:?}"))
        })
        .collect()
}
fn with_container_context<T>(
    rows: Option<&[ContainerRow]>,
    computation: turbo_dom_core::rtdom::computed_css::ComputationLimits,
    read: impl FnOnce(Option<ContainerMatchContext<'_>>) -> Result<T, String>,
) -> Result<T, String> {
    let Some(rows) = rows else {
        return read(None);
    };
    let parsed = container_contexts(rows, computation)?;
    let units: Vec<Vec<_>> = rows
        .iter()
        .map(|row| {
            row.unit_bases
                .iter()
                .map(|(name, value)| (name.as_str(), *value))
                .collect()
        })
        .collect();
    let lengths: Vec<_> = units
        .iter()
        .map(|unit_bases| LengthContext { unit_bases })
        .collect();
    let ancestors: Vec<_> = rows
        .iter()
        .zip(&parsed)
        .zip(&lengths)
        .map(|((row, context), length_context)| ContainerAncestor {
            id: row.id,
            names: &context.names,
            kind: context.kind,
            inline_axis: context.inline_axis,
            scroll_state: context.scroll_state,
            size: None,
            length_context,
        })
        .collect();
    let measurements: ContainerMeasurements = rows
        .iter()
        .map(|row| {
            (
                row.id,
                PartialContentSize {
                    width_px: row.width_px,
                    height_px: row.height_px,
                },
            )
        })
        .collect();
    read(Some(ContainerMatchContext {
        ancestors: &ancestors,
        measurements: Some(&measurements),
        limits: computation,
    }))
}
struct StyleInput<'a> {
    answers: &'a AnswerMaps,
    contexts: &'a [ContextRoot],
    route_budget: &'a mut RouteBudget,
}
fn compute_with_answers(
    prepared: &PreparedStyles,
    facts: &TargetFacts<'_>,
    inline: Option<&CssText>,
    parent: Option<&ComputedStyle>,
    context: &TargetContext<'_>,
    limits: ResolveLimits,
    answers: &AnswerMaps,
) -> Result<ComputedStyle, turbo_dom_core::rtdom::computed_css::resolve::ResolveError> {
    #[cfg(test)]
    prefix::count(0);
    match answers {
        AnswerMaps::Legacy(_) => compute_style(prepared, facts, inline, parent, context, limits),
        AnswerMaps::Context(answers) => compute_style_with_context_answers(
            prepared,
            facts,
            inline,
            parent,
            context,
            limits,
            ContextAnswers {
                selectors: &answers.selectors,
                boundaries: &answers.boundaries,
            },
        ),
    }
}
type RendererDefaults = Vec<(&'static str, CssText)>;
fn renderer_defaults(
    values: &BTreeMap<String, CssText>,
    initial: &InitialContext<'_>,
    limits: turbo_dom_core::rtdom::computed_css::ComputationLimits,
) -> Result<RendererDefaults, turbo_dom_core::rtdom::computed_css::ComputedCssError> {
    #[cfg(test)]
    prefix::count(3);
    renderer_initial_preferences(values, initial, limits)
}
fn style<R: std::borrow::Borrow<ComputedStyle>>(
    mut target: Target,
    prepared: &PreparedStyles,
    parent: Option<&ComputedStyle>,
    limits: Limits,
    input: StyleInput<'_>,
    usage: &mut Usage,
    compute: impl FnOnce(
        &PreparedStyles,
        &TargetFacts<'_>,
        Option<&CssText>,
        Option<&ComputedStyle>,
        &TargetContext<'_>,
        ResolveLimits,
        &AnswerMaps,
    ) -> Result<R, turbo_dom_core::rtdom::computed_css::resolve::ResolveError>,
) -> Result<(R, RendererDefaults, Context), String> {
    let empty = LegacyAnswers::default();
    let legacy = match input.answers {
        AnswerMaps::Legacy(legacy) => legacy,
        AnswerMaps::Context(_) => &empty,
    };
    let inline = target.inline.take().map(CssText::from_units);
    let routes = routes(&target, input.contexts, input.route_budget)?;
    let bases: Vec<_> = target
        .context
        .unit_bases
        .iter()
        .map(|(name, value)| (name.as_str(), *value))
        .collect();
    let font_bases: Vec<_> = target
        .context
        .font_size_unit_bases
        .iter()
        .map(|(name, value)| (name.as_str(), *value))
        .collect();
    let context = TargetContext {
        tree_scope: target.tree_scope,
        scope_depth: target.scope_depth,
        values: ValueContext {
            initial: InitialContext {
                color: &target.context.initial_color,
                font_family: &target.context.initial_font_family,
                font_size: &target.context.initial_font_size,
            },
            unit_bases: &bases,
            font_size_unit_bases: &font_bases,
            is_root: target.context.is_root,
        },
    };
    let renderer_limits = limits;
    let computation = limits.computation.into();
    let limits = ResolveLimits {
        matching_decisions: limits.matching_decisions,
        inline: InlineLimits {
            computation,
            declarations: limits.inline_declarations,
            properties: limits.inline_properties,
        },
        custom: CustomCascadeLimits {
            computation,
            rollbacks: limits.custom_rollbacks,
        },
        values: ValueLimits {
            computation,
            retained_units: limits.value_retained_units,
        },
    };
    let (computed, extra) = with_container_context(
        target.container_ancestors.as_deref(),
        computation,
        |containers| {
            let facts = TargetFacts {
                path: &target.path,
                implicit_scope_root: target.implicit_scope_root,
                pseudo: target.pseudo.as_deref(),
                selectors: &legacy.selectors,
                boundaries: &legacy.boundaries,
                routes: routes.as_ref(),
                containers,
            };
            let computed = compute(
                prepared,
                &facts,
                inline.as_ref(),
                parent,
                &context,
                limits,
                input.answers,
            )
            .map_err(|error| format!("CSSBackendResolve:{error:?}"))?;
            usage.result(computed.borrow(), renderer_limits)?;
            let mut retained: turbo_dom_core::rtdom::computed_css::ComputationLimits =
                renderer_limits.computation.into();
            retained.max_total_units = retained
                .max_total_units
                .min(renderer_limits.retained_result_units - usage.output);
            let extra = renderer_defaults(
                &computed.borrow().values.values,
                &context.values.initial,
                retained,
            )
            .map_err(|error| format!("CSSBackendResolve:{error:?}"))?;
            for (name, value) in &extra {
                add(
                    &mut usage.output,
                    name.len() + value.as_units().len(),
                    renderer_limits.retained_result_units,
                )?;
            }
            Ok((computed, extra))
        },
    )?;
    Ok((computed, extra, target.context))
}
#[cfg(test)]
thread_local! { static TRANSPORT_WORK: std::cell::Cell<(usize,usize)> = const { std::cell::Cell::new((0,0)) }; }
#[cfg(test)]
pub(crate) fn take_transport_work() -> (usize, usize) {
    TRANSPORT_WORK.with(|count| count.replace((0, 0)))
}
fn result_row(id: u32, style: &ComputedStyle, extra: RendererDefaults) -> ResultRow {
    #[cfg(test)]
    TRANSPORT_WORK.with(|count| {
        let (rows, wires) = count.get();
        count.set((rows + 1, wires));
    });
    let mut renderer_values: BTreeMap<_, _> = style
        .values
        .values
        .iter()
        .map(|(name, value)| (name.clone(), value.as_units().to_vec()))
        .collect();
    for (name, value) in extra {
        renderer_values.insert(name.to_owned(), value.as_units().to_vec());
    }
    let values = style
        .public_keys
        .iter()
        .filter_map(|name| {
            style
                .values
                .values
                .get(name)
                .map(|value| (name.clone(), value.as_units().to_vec()))
        })
        .collect();
    ResultRow {
        id,
        values,
        renderer_values,
        public_keys: style.public_keys.iter().cloned().collect(),
        declared_text_decoration: style.declared_text_decoration.as_ref().map(|marker| {
            DeclaredDecoration {
                value: marker.value.as_units().to_vec(),
                origin: origin_name(marker.origin),
                important: marker.important,
                inline: marker.inline,
                order: marker.order,
            }
        }),
        custom: style
            .custom
            .as_map()
            .iter()
            .map(|(name, value)| (name.clone(), value.as_units().to_vec()))
            .collect(),
        font_size_px: style.values.font_size_px,
        root_font_size_px: style.values.root_font_size_px,
    }
}

struct Batch<'a> {
    prepared: &'a PreparedStyles,
    limits: Limits,
    usage: Usage,
    styles: BTreeMap<u32, ComputedStyle>,
    output: Vec<ResultRow>,
    native_order: Vec<u32>,
    native_extra: BTreeMap<u32, RendererDefaults>,
    retain_native: bool,
    retained_contexts: Option<Vec<Context>>,
    retain_last_context: bool,
    last_context: Option<Context>,
    answers: &'a AnswerMaps,
    contexts: &'a [ContextRoot],
    route_budget: RouteBudget,
}
impl Batch<'_> {
    fn target(&mut self, target: Target) -> Result<(), String> {
        self.usage.target(&target, self.limits)?;
        let id = target.id;
        if self.styles.contains_key(&id) {
            return Err(fail("DuplicateTarget"));
        }
        let parent = target
            .parent_id
            .map(|id| self.styles.get(&id).ok_or_else(|| fail("MissingParent")))
            .transpose()?;
        let (computed, extra, context) = style(
            target,
            self.prepared,
            parent,
            self.limits,
            StyleInput {
                answers: self.answers,
                contexts: self.contexts,
                route_budget: &mut self.route_budget,
            },
            &mut self.usage,
            compute_with_answers,
        )?;
        if self.retain_native {
            self.native_order.push(id);
            self.native_extra.insert(id, extra);
        } else {
            self.output.push(result_row(id, &computed, extra));
        }
        self.styles.insert(id, computed);
        if let Some(contexts) = &mut self.retained_contexts {
            contexts.push(context);
        } else if self.retain_last_context {
            self.last_context = Some(context);
        }
        Ok(())
    }
}
struct ValidatedMatching {
    answers: AnswerMaps,
    contexts: Vec<ContextRoot>,
    rows: usize,
    ids: usize,
}
impl Matching {
    fn validate<T>(
        self,
        limits: Limits,
        measure: impl FnOnce(&Self) -> T,
    ) -> Result<(ValidatedMatching, T), String> {
        let mut usage = Usage::default();
        usage.common(&self, limits)?;
        let retained = measure(&self);
        let domains = domains(self.domains)?;
        let answers = answer_maps(
            &self.context_roots,
            self.selector_answers,
            self.scope_answers,
            self.context_answers,
            &domains,
        )?;
        let contexts = self
            .context_roots
            .into_iter()
            .map(|row| ContextRoot {
                tree_scope: row.tree_scope,
                root: row.root,
                host: row.host,
                parent_tree_scope: row.parent_tree_scope,
            })
            .collect();
        Ok((
            ValidatedMatching {
                answers,
                contexts,
                rows: usage.rows,
                ids: usage.ids,
            },
            retained,
        ))
    }
}
fn parse<T: serde::de::DeserializeOwned>(wire: &str) -> Result<T, String> {
    serde_json::from_str(wire).map_err(|error| format!("CSSBackendTransport:{error}"))
}

#[cfg(any(feature = "napi-bind", test))]
#[path = "css_retained_matching.rs"]
pub(super) mod retained;

impl<C> ResolveInput<C> {
    fn validate(&self) -> Result<(), String> {
        if self.abi_version != 1 {
            return Err(fail("AbiVersion"));
        }
        if self.targets.len() > self.limits.targets {
            return Err(fail("ResourceLimit"));
        }
        Ok(())
    }
}
fn parse_resolve_batch(source: &str) -> Result<(ResolveInput, ValidatedMatching), String> {
    let request: Request = parse(source)?;
    let input = ResolveInput {
        abi_version: request.abi_version,
        targets: request.targets,
        limits: request.limits,
    };
    input.validate()?;
    let (matching, ()) = Matching {
        context_roots: request.context_roots,
        domains: request.domains,
        selector_answers: request.selector_answers,
        scope_answers: request.scope_answers,
        context_answers: request.context_answers,
    }
    .validate(input.limits, |_| ())?;
    Ok((input, matching))
}
pub(super) fn resolve_batch(prepared: &PreparedStyles, source: &str) -> Result<String, String> {
    let (input, matching) = parse_resolve_batch(source)?;
    apply_matching(prepared, input, &matching)
}
// G2: compact binary wire for the resolve response. Same cascade; only the final
// transport encode differs from `resolve_batch` (JSON). Opt-in, never the default.
pub(super) fn resolve_batch_bin(
    prepared: &PreparedStyles,
    source: &str,
) -> Result<Vec<u8>, String> {
    let (input, matching) = parse_resolve_batch(source)?;
    apply_matching_bin(prepared, input, &matching)
}
fn apply_matching_bin(
    prepared: &PreparedStyles,
    input: ResolveInput,
    matching: &ValidatedMatching,
) -> Result<Vec<u8>, String> {
    let batch = resolve_targets(prepared, input, matching, false, false, false)?;
    Ok(result_bin::encode_rows(
        prepared.is_geometry_only(),
        &batch.output,
    ))
}
fn apply_matching(
    prepared: &PreparedStyles,
    input: ResolveInput,
    matching: &ValidatedMatching,
) -> Result<String, String> {
    let batch = resolve_targets(prepared, input, matching, false, false, false)?;
    encode_rows(prepared.is_geometry_only(), batch.output)
}
#[cfg(any(feature = "napi-bind", test))]
fn apply_matching_receipt(
    prepared: &PreparedStyles,
    input: ResolveInput,
    matching: &ValidatedMatching,
    retain_contexts: bool,
) -> Result<(String, Option<Vec<Context>>), String> {
    let batch = resolve_targets(prepared, input, matching, false, retain_contexts, false)?;
    let response = encode_rows(prepared.is_geometry_only(), batch.output)?;
    Ok((response, batch.retained_contexts))
}
fn encode_rows(geometry_only: bool, rows: Vec<ResultRow>) -> Result<String, String> {
    #[cfg(test)]
    TRANSPORT_WORK.with(|count| {
        let (rows, wires) = count.get();
        count.set((rows, wires + 1));
    });
    serde_json::to_string(&WireResult {
        abi_version: 1,
        geometry_only,
        targets: WireRows(&rows),
    })
    .map_err(|error| format!("CSSBackendTransport:{error}"))
}
// Preserve the legacy Value serializer's sorted keys without building its tree.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WireResult<'a> {
    abi_version: u32,
    geometry_only: bool,
    targets: WireRows<'a>,
}
// Workspace feature unification can enable serde_json's insertion-order maps.
// Probe once; both legacy encodings must stay byte-identical.
static SORTED_RESULT_KEYS: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    let mut probe = serde_json::Map::new();
    probe.insert("z".into(), serde_json::Value::Null);
    probe.insert("a".into(), serde_json::Value::Null);
    probe.keys().next().is_some_and(|key| key == "a")
});
struct WireRows<'a>(&'a [ResultRow]);
impl Serialize for WireRows<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut sequence = serializer.serialize_seq(Some(self.0.len()))?;
        let sorted = *SORTED_RESULT_KEYS;
        for row in self.0 {
            if sorted {
                sequence.serialize_element(&WireRow::from(row))?;
            } else {
                sequence.serialize_element(row)?;
            }
        }
        sequence.end()
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WireRow<'a> {
    custom: &'a BTreeMap<String, Vec<u16>>,
    declared_text_decoration: Option<WireDecoration<'a>>,
    font_size_px: f64,
    id: u32,
    public_keys: &'a [String],
    renderer_values: &'a BTreeMap<String, Vec<u16>>,
    root_font_size_px: f64,
    values: &'a BTreeMap<String, Vec<u16>>,
}
impl<'a> From<&'a ResultRow> for WireRow<'a> {
    fn from(row: &'a ResultRow) -> Self {
        Self {
            custom: &row.custom,
            declared_text_decoration: row
                .declared_text_decoration
                .as_ref()
                .map(WireDecoration::from),
            font_size_px: row.font_size_px,
            id: row.id,
            public_keys: &row.public_keys,
            renderer_values: &row.renderer_values,
            root_font_size_px: row.root_font_size_px,
            values: &row.values,
        }
    }
}
#[derive(Serialize)]
struct WireDecoration<'a> {
    important: bool,
    inline: bool,
    order: (usize, usize),
    origin: &'a str,
    value: &'a [u16],
}
impl<'a> From<&'a DeclaredDecoration> for WireDecoration<'a> {
    fn from(value: &'a DeclaredDecoration) -> Self {
        Self {
            important: value.important,
            inline: value.inline,
            order: value.order,
            origin: value.origin,
            value: &value.value,
        }
    }
}
// G2 compact binary codec for the resolve response. Little-endian throughout.
// Layout (decoder lives in src/runtime/css-binary-codec.mjs):
//   u8 geometryOnly, u32 rowCount, then each row:
//   u32 id, f64 fontSizePx, f64 rootFontSizePx, decoration,
//   map values, map rendererValues, map custom, u32 keyCount, keyCount * str.
// map = u32 entryCount, then entryCount * (str key, units value).
// str = u32 byteLen + utf8 bytes. units = u32 count + count * u16. decoration =
// u8 present; if 1: units value, str origin, u8 important, u8 inline, u32 o0, u32 o1.
mod result_bin {
    use super::{BTreeMap, DeclaredDecoration, ResultRow};
    fn put_u32(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    fn put_f64(out: &mut Vec<u8>, value: f64) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    fn put_str(out: &mut Vec<u8>, value: &str) {
        put_u32(out, value.len() as u32);
        out.extend_from_slice(value.as_bytes());
    }
    fn put_units(out: &mut Vec<u8>, units: &[u16]) {
        put_u32(out, units.len() as u32);
        for &unit in units {
            out.extend_from_slice(&unit.to_le_bytes());
        }
    }
    fn put_map(out: &mut Vec<u8>, map: &BTreeMap<String, Vec<u16>>) {
        put_u32(out, map.len() as u32);
        for (key, value) in map {
            put_str(out, key);
            put_units(out, value);
        }
    }
    fn put_decoration(out: &mut Vec<u8>, decoration: Option<&DeclaredDecoration>) {
        let Some(decoration) = decoration else {
            out.push(0);
            return;
        };
        out.push(1);
        put_units(out, &decoration.value);
        put_str(out, decoration.origin);
        out.push(u8::from(decoration.important));
        out.push(u8::from(decoration.inline));
        put_u32(out, decoration.order.0 as u32);
        put_u32(out, decoration.order.1 as u32);
    }
    fn put_row(out: &mut Vec<u8>, row: &ResultRow) {
        put_u32(out, row.id);
        put_f64(out, row.font_size_px);
        put_f64(out, row.root_font_size_px);
        put_decoration(out, row.declared_text_decoration.as_ref());
        put_map(out, &row.values);
        put_map(out, &row.renderer_values);
        put_map(out, &row.custom);
        put_u32(out, row.public_keys.len() as u32);
        for key in &row.public_keys {
            put_str(out, key);
        }
    }
    pub(super) fn encode_rows(geometry_only: bool, rows: &[ResultRow]) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(u8::from(geometry_only));
        put_u32(&mut out, rows.len() as u32);
        for row in rows {
            put_row(&mut out, row);
        }
        out
    }
}
fn resolve_targets<'a>(
    prepared: &'a PreparedStyles,
    input: ResolveInput,
    matching: &'a ValidatedMatching,
    retain_native: bool,
    retain_contexts: bool,
    retain_last_context: bool,
) -> Result<Batch<'a>, String> {
    let limits = input.limits;
    if matching.rows > limits.answer_rows || matching.ids > limits.answer_ids {
        return Err(fail("ResourceLimit"));
    }
    let mut batch = Batch {
        prepared,
        limits,
        usage: Usage {
            rows: matching.rows,
            ids: matching.ids,
            ..Usage::default()
        },
        styles: BTreeMap::new(),
        output: Vec::new(),
        native_order: Vec::new(),
        native_extra: BTreeMap::new(),
        retain_native,
        retained_contexts: (retain_contexts && input.targets.len() <= 16).then(Vec::new),
        retain_last_context,
        last_context: None,
        answers: &matching.answers,
        contexts: &matching.contexts,
        route_budget: RouteBudget {
            contexts: limits.routing_contexts,
            path_units: limits.path_nodes,
        },
    };
    for target in input.targets {
        batch.target(target)?;
    }
    Ok(batch)
}

#[cfg(any(feature = "napi-bind", test))]
#[path = "css_native_state.rs"]
pub(crate) mod native_state;
#[cfg(any(feature = "napi-bind", test))]
fn apply_native_state(
    prepared: &PreparedStyles,
    input: ResolveInput,
    matching: &ValidatedMatching,
) -> Result<native_state::NativeStyleState, String> {
    apply_state(prepared, input, matching, None)
}
#[cfg(any(feature = "napi-bind", test))]
fn apply_state(
    prepared: &PreparedStyles,
    input: ResolveInput,
    matching: &ValidatedMatching,
    receipt_allowance: Option<usize>,
) -> Result<native_state::NativeStyleState, String> {
    let limits = input.limits;
    let batch = resolve_targets(
        prepared,
        input,
        matching,
        true,
        false,
        receipt_allowance.is_some(),
    )?;
    let mut state = native_state::NativeStyleState::new(
        prepared.is_geometry_only(),
        batch.native_order.into_boxed_slice(),
        batch.styles,
        batch.native_extra,
    );
    if let (Some(context), Some(allowance)) = (batch.last_context, receipt_allowance) {
        let receipt = prefix::Receipt::new(context, limits);
        if state.payload_bytes().saturating_add(receipt.bytes()) <= allowance {
            state.receipt = Some(std::sync::Arc::new(receipt));
        }
    }
    Ok(state)
}

#[cfg(test)]
#[path = "css_resolve_context_tests.rs"]
mod context_tests;

#[cfg(any(feature = "napi-bind", test))]
#[path = "css_assembly_prefix.rs"]
pub(crate) mod prefix;

#[cfg(test)]
#[path = "css_result_wire_tests.rs"]
mod result_wire_tests;
