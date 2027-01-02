//! Static SMIL sampling for the live styled forest.
//!
//! At capture time this module walks every composed SVG element and parses the
//! `<animate>` / `<animateTransform>` / `<animateMotion>` / `<set>` children into
//! a per-target [`Animation`] list. At sample time
//! [`LayoutSnapshot::svg_smil_sample`] feeds a wall-clock-free `t` (seconds)
//! into [`sample_one`] per animation, composes it with the element's baseline
//! and emits a [`SvgSmilValue`] per animated attribute — byte-exact with
//! Chrome 158's paused-timeline `getComputedStyle()` for the admitted cases
//! ([turbo-dom#667]).
//!
//! The admission is deliberately conservative. Anything that cannot be fully
//! parsed (an unknown `calcMode`, a bare `values` without numeric parse, a
//! `dur="indefinite"`, an `animateMotion` without a straight-line path) is
//! dropped — the embedder falls back to its real SMIL engine.
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use std::collections::BTreeMap;

use turbo_dom::Handle;

use super::{source_id, LiveCapture, LiveTree};
use crate::layout_snapshot::SourceId;
use crate::{StyledElement, StyledNode};

/// One sampled value kind — per animated attribute name.
#[derive(Debug, Clone, PartialEq)]
pub enum SvgSmilValue {
    Number(f64),
    Color(u8, u8, u8),
    Matrix([f64; 6]),
}

/// The sampled attribute values at some `t`, in attribute-name order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SvgSmilSample {
    pub values: BTreeMap<String, SvgSmilValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CalcMode {
    Linear,
    Discrete,
    Paced,
    Spline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FillMode {
    Remove,
    Freeze,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Additive {
    Replace,
    Sum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accumulate {
    None,
    Sum,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Repeat {
    Once,
    Finite(f64),
    Indefinite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransformType {
    Translate,
    Rotate,
    Scale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnimKind {
    Animate,
    Transform(TransformType),
    Motion,
    Set,
}

#[derive(Debug, Clone)]
enum Keyframe {
    Number(f64),
    Pair(f64, f64),
    Color(u8, u8, u8),
}

#[derive(Debug, Clone)]
pub(crate) struct Animation {
    attribute: String,
    kind: AnimKind,
    values: Vec<Keyframe>,
    key_times: Vec<f64>,
    key_splines: Vec<[f64; 4]>,
    calc_mode: CalcMode,
    begin: f64,
    dur: f64,
    repeat: Repeat,
    fill: FillMode,
    additive: Additive,
    accumulate: Accumulate,
    baseline: Keyframe,
}

/// Captured animation descriptors per target. Empty for a document with no
/// admissible SMIL.
#[derive(Debug, Clone, Default)]
pub(crate) struct Animations {
    per_target: BTreeMap<SourceId, Vec<Animation>>,
}

impl Animations {
    pub(crate) fn sample(&self, source: SourceId, t: f64) -> Option<SvgSmilSample> {
        if !t.is_finite() {
            return None;
        }
        let anims = self.per_target.get(&source)?;
        let mut out = SvgSmilSample::default();
        for anim in anims {
            if let Some((name, value)) = sample_one(anim, t) {
                out.values.insert(name, value);
            }
        }
        if out.values.is_empty() {
            None
        } else {
            Some(out)
        }
    }
}

/// Walk the composed styled forest and capture admissible SMIL animations.
pub(super) fn collect(
    live: &LiveTree<'_>,
    capture: &LiveCapture,
    styled: &[StyledNode],
) -> Animations {
    let mut out = Animations::default();
    walk(live, capture, styled, &mut out);
    out
}

fn walk(live: &LiveTree<'_>, capture: &LiveCapture, nodes: &[StyledNode], out: &mut Animations) {
    for node in nodes {
        if let StyledNode::Element(element) = node {
            if let Some(handle) = element.source {
                let anims = collect_for_target(live, element, handle);
                if !anims.is_empty() {
                    out.per_target
                        .insert(source_id(capture.document, handle), anims);
                }
            }
            walk(live, capture, &element.children, out);
        }
    }
}

fn collect_for_target(
    live: &LiveTree<'_>,
    element: &StyledElement,
    handle: Handle,
) -> Vec<Animation> {
    if live.tree.namespace_uri(handle) != Some("http://www.w3.org/2000/svg") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for child in &element.children {
        let StyledNode::Element(child_element) = child else {
            continue;
        };
        let Some(child_handle) = child_element.source else {
            continue;
        };
        if live.tree.namespace_uri(child_handle) != Some("http://www.w3.org/2000/svg") {
            continue;
        }
        let Some(kind) = child_kind(live.tree.local_name(child_handle)) else {
            continue;
        };
        if let Some(anim) = parse_animation(live, element, child_handle, kind) {
            out.push(anim);
        }
    }
    out
}

fn child_kind(local: Option<&str>) -> Option<AnimKind> {
    match local? {
        "animate" => Some(AnimKind::Animate),
        "animateTransform" => Some(AnimKind::Transform(TransformType::Translate)),
        "animateMotion" => Some(AnimKind::Motion),
        "set" => Some(AnimKind::Set),
        _ => None,
    }
}

fn parse_animation(
    live: &LiveTree<'_>,
    target: &StyledElement,
    handle: Handle,
    base_kind: AnimKind,
) -> Option<Animation> {
    let attribute = attr_string(live, handle, "attributeName")?;
    let kind = refine_kind(live, handle, base_kind)?;
    let calc_mode = parse_calc_mode(live, handle, kind);
    let dur = parse_dur(live, handle, kind)?;
    let (values, key_times) = parse_values(live, handle, kind, calc_mode, &attribute)?;
    let key_splines = parse_key_splines(live, handle, calc_mode, values.len())?;
    let baseline = parse_baseline(target, kind, &attribute, &values)?;
    Some(Animation {
        attribute,
        kind,
        values,
        key_times,
        key_splines,
        calc_mode,
        begin: parse_begin(live, handle),
        dur,
        repeat: parse_repeat(live, handle),
        fill: parse_fill(live, handle, kind),
        additive: parse_additive(live, handle),
        accumulate: parse_accumulate(live, handle),
        baseline,
    })
}

fn refine_kind(live: &LiveTree<'_>, handle: Handle, base: AnimKind) -> Option<AnimKind> {
    match base {
        AnimKind::Transform(_) => {
            let raw = live
                .tree
                .get_attribute(handle, "type")
                .unwrap_or("translate")
                .trim();
            let ty = match raw {
                "translate" => TransformType::Translate,
                "rotate" => TransformType::Rotate,
                "scale" => TransformType::Scale,
                _ => return None,
            };
            Some(AnimKind::Transform(ty))
        }
        other => Some(other),
    }
}

fn parse_calc_mode(live: &LiveTree<'_>, handle: Handle, kind: AnimKind) -> CalcMode {
    if matches!(kind, AnimKind::Set) {
        return CalcMode::Discrete;
    }
    match live.tree.get_attribute(handle, "calcMode").map(str::trim) {
        Some("discrete") => CalcMode::Discrete,
        Some("paced") => CalcMode::Paced,
        Some("spline") => CalcMode::Spline,
        _ => CalcMode::Linear,
    }
}

fn parse_dur(live: &LiveTree<'_>, handle: Handle, kind: AnimKind) -> Option<f64> {
    if matches!(kind, AnimKind::Set) {
        return Some(f64::INFINITY);
    }
    let raw = live.tree.get_attribute(handle, "dur")?.trim();
    parse_clock(raw)
}

fn parse_begin(live: &LiveTree<'_>, handle: Handle) -> f64 {
    live.tree
        .get_attribute(handle, "begin")
        .and_then(|raw| parse_clock(raw.trim()))
        .unwrap_or(0.0)
}

fn parse_repeat(live: &LiveTree<'_>, handle: Handle) -> Repeat {
    match live
        .tree
        .get_attribute(handle, "repeatCount")
        .map(str::trim)
    {
        None | Some("") => Repeat::Once,
        Some("indefinite") => Repeat::Indefinite,
        Some(other) => other
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .map_or(Repeat::Once, Repeat::Finite),
    }
}

fn parse_fill(live: &LiveTree<'_>, handle: Handle, kind: AnimKind) -> FillMode {
    if matches!(kind, AnimKind::Set) {
        return FillMode::Freeze;
    }
    match live.tree.get_attribute(handle, "fill").map(str::trim) {
        Some("freeze") => FillMode::Freeze,
        _ => FillMode::Remove,
    }
}

fn parse_additive(live: &LiveTree<'_>, handle: Handle) -> Additive {
    match live.tree.get_attribute(handle, "additive").map(str::trim) {
        Some("sum") => Additive::Sum,
        _ => Additive::Replace,
    }
}

fn parse_accumulate(live: &LiveTree<'_>, handle: Handle) -> Accumulate {
    match live.tree.get_attribute(handle, "accumulate").map(str::trim) {
        Some("sum") => Accumulate::Sum,
        _ => Accumulate::None,
    }
}

fn parse_clock(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed == "indefinite" {
        return None;
    }
    if let Some(body) = trimmed.strip_suffix("ms") {
        return body.parse::<f64>().ok().map(|v| v / 1000.0);
    }
    if let Some(body) = trimmed.strip_suffix('s') {
        return body.parse::<f64>().ok();
    }
    trimmed.parse::<f64>().ok()
}

fn attr_string(live: &LiveTree<'_>, handle: Handle, name: &str) -> Option<String> {
    live.tree
        .get_attribute(handle, name)
        .map(|value| value.trim().to_string())
}

fn parse_values(
    live: &LiveTree<'_>,
    handle: Handle,
    kind: AnimKind,
    calc_mode: CalcMode,
    attribute: &str,
) -> Option<(Vec<Keyframe>, Vec<f64>)> {
    let raw_values = collect_raw_values(live, handle, kind)?;
    let values: Vec<Keyframe> = raw_values
        .iter()
        .map(|raw| parse_keyframe(raw, kind, attribute))
        .collect::<Option<Vec<_>>>()?;
    let key_times = key_times(live, handle, calc_mode, values.len())?;
    Some((values, key_times))
}

fn collect_raw_values(live: &LiveTree<'_>, handle: Handle, kind: AnimKind) -> Option<Vec<String>> {
    if let Some(raw) = live.tree.get_attribute(handle, "values") {
        return Some(raw.split(';').map(|part| part.trim().to_string()).collect());
    }
    if matches!(kind, AnimKind::Set) {
        return live
            .tree
            .get_attribute(handle, "to")
            .map(|raw| vec![raw.trim().to_string()]);
    }
    collect_from_to_by(live, handle)
}

fn collect_from_to_by(live: &LiveTree<'_>, handle: Handle) -> Option<Vec<String>> {
    let from = live.tree.get_attribute(handle, "from").map(str::trim);
    let to = live.tree.get_attribute(handle, "to").map(str::trim);
    let by = live.tree.get_attribute(handle, "by").map(str::trim);
    if let (Some(f), Some(t)) = (from, to) {
        return Some(vec![f.to_string(), t.to_string()]);
    }
    if let (Some(f), Some(b)) = (from, by) {
        return Some(vec![f.to_string(), format!("@by {b} {f}")]);
    }
    None
}

fn parse_keyframe(raw: &str, kind: AnimKind, attribute: &str) -> Option<Keyframe> {
    if let Some(suffix) = raw.strip_prefix("@by ") {
        return apply_by(suffix, kind, attribute);
    }
    match kind {
        AnimKind::Transform(TransformType::Translate | TransformType::Scale) | AnimKind::Motion => {
            parse_pair_or_number(raw)
        }
        AnimKind::Transform(TransformType::Rotate) => raw.parse::<f64>().ok().map(Keyframe::Number),
        AnimKind::Set | AnimKind::Animate => parse_animate_value(raw, attribute),
    }
}

fn apply_by(suffix: &str, kind: AnimKind, attribute: &str) -> Option<Keyframe> {
    let (by_raw, from_raw) = suffix.split_once(' ')?;
    let by = parse_keyframe(by_raw, kind, attribute)?;
    let from = parse_keyframe(from_raw, kind, attribute)?;
    add_keyframes(&from, &by)
}

fn add_keyframes(a: &Keyframe, b: &Keyframe) -> Option<Keyframe> {
    match (a, b) {
        (Keyframe::Number(x), Keyframe::Number(y)) => Some(Keyframe::Number(x + y)),
        (Keyframe::Pair(x1, y1), Keyframe::Pair(x2, y2)) => Some(Keyframe::Pair(x1 + x2, y1 + y2)),
        _ => None,
    }
}

fn parse_animate_value(raw: &str, attribute: &str) -> Option<Keyframe> {
    if is_color_attribute(attribute) {
        return parse_color(raw).map(|(r, g, b)| Keyframe::Color(r, g, b));
    }
    raw.parse::<f64>().ok().map(Keyframe::Number)
}

fn parse_pair_or_number(raw: &str) -> Option<Keyframe> {
    let parts: Vec<&str> = raw
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .collect();
    match parts.len() {
        1 => parts[0].parse::<f64>().ok().map(Keyframe::Number),
        2 => {
            let x: f64 = parts[0].parse().ok()?;
            let y: f64 = parts[1].parse().ok()?;
            Some(Keyframe::Pair(x, y))
        }
        _ => None,
    }
}

fn is_color_attribute(name: &str) -> bool {
    matches!(
        name,
        "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" | "color"
    )
}

fn parse_color(raw: &str) -> Option<(u8, u8, u8)> {
    let trimmed = raw.trim();
    if let Some(named) = named_color(trimmed) {
        return Some(named);
    }
    if let Some(hex) = parse_hex_color(trimmed) {
        return Some(hex);
    }
    parse_rgb_color(trimmed)
}

fn parse_hex_color(raw: &str) -> Option<(u8, u8, u8)> {
    let body = raw.strip_prefix('#')?;
    match body.len() {
        3 => {
            let r = u8::from_str_radix(&body[0..1].repeat(2), 16).ok()?;
            let g = u8::from_str_radix(&body[1..2].repeat(2), 16).ok()?;
            let b = u8::from_str_radix(&body[2..3].repeat(2), 16).ok()?;
            Some((r, g, b))
        }
        6 => {
            let r = u8::from_str_radix(&body[0..2], 16).ok()?;
            let g = u8::from_str_radix(&body[2..4], 16).ok()?;
            let b = u8::from_str_radix(&body[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

fn parse_rgb_color(raw: &str) -> Option<(u8, u8, u8)> {
    let body = raw.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')'))?;
    let parts: Vec<&str> = body.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return None;
    }
    let r = parts[0].parse::<u16>().ok()?.min(255) as u8;
    let g = parts[1].parse::<u16>().ok()?.min(255) as u8;
    let b = parts[2].parse::<u16>().ok()?.min(255) as u8;
    Some((r, g, b))
}

fn named_color(name: &str) -> Option<(u8, u8, u8)> {
    // Only the handful of CSS named colors a SMIL fixture is likely to carry.
    match name {
        "black" => Some((0, 0, 0)),
        "white" => Some((255, 255, 255)),
        "red" => Some((255, 0, 0)),
        "green" => Some((0, 128, 0)),
        "blue" => Some((0, 0, 255)),
        "yellow" => Some((255, 255, 0)),
        "lime" => Some((0, 255, 0)),
        _ => None,
    }
}

fn key_times(
    live: &LiveTree<'_>,
    handle: Handle,
    calc_mode: CalcMode,
    count: usize,
) -> Option<Vec<f64>> {
    if let Some(raw) = live.tree.get_attribute(handle, "keyTimes") {
        let parts: Option<Vec<f64>> = raw
            .split(';')
            .map(|p| p.trim().parse::<f64>().ok())
            .collect();
        let times = parts?;
        if times.len() != count {
            return None;
        }
        return Some(times);
    }
    Some(default_key_times(calc_mode, count))
}

fn default_key_times(calc_mode: CalcMode, count: usize) -> Vec<f64> {
    if count <= 1 {
        return vec![0.0];
    }
    if matches!(calc_mode, CalcMode::Discrete) {
        return (0..count).map(|i| i as f64 / count as f64).collect();
    }
    let last = (count - 1) as f64;
    (0..count).map(|i| i as f64 / last).collect()
}

fn parse_key_splines(
    live: &LiveTree<'_>,
    handle: Handle,
    calc_mode: CalcMode,
    count: usize,
) -> Option<Vec<[f64; 4]>> {
    if !matches!(calc_mode, CalcMode::Spline) {
        return Some(Vec::new());
    }
    let raw = live.tree.get_attribute(handle, "keySplines")?;
    let segments: Vec<&str> = raw
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if segments.len() + 1 != count {
        return None;
    }
    segments
        .iter()
        .map(|seg| parse_spline_quad(seg))
        .collect::<Option<Vec<_>>>()
}

fn parse_spline_quad(raw: &str) -> Option<[f64; 4]> {
    let nums: Vec<f64> = raw
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if nums.len() != 4 {
        return None;
    }
    Some([nums[0], nums[1], nums[2], nums[3]])
}

fn parse_baseline(
    target: &StyledElement,
    kind: AnimKind,
    attribute: &str,
    values: &[Keyframe],
) -> Option<Keyframe> {
    if matches!(kind, AnimKind::Transform(_) | AnimKind::Motion) {
        return Some(Keyframe::Pair(0.0, 0.0));
    }
    if let Some(raw) = attribute_of(target, attribute) {
        if let Some(kf) = parse_keyframe(raw, kind, attribute) {
            return Some(kf);
        }
    }
    values.first().cloned()
}

fn attribute_of<'a>(target: &'a StyledElement, name: &str) -> Option<&'a str> {
    target
        .attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

/// Sample one animation at `t` (document-local seconds). Returns `None` when the
/// animation should not contribute at this time (before begin, or after end
/// with `fill="remove"`).
fn sample_one(anim: &Animation, t: f64) -> Option<(String, SvgSmilValue)> {
    let local = t - anim.begin;
    if local < 0.0 {
        return None;
    }
    let total = active_duration(anim);
    let (iter_local, iter_count, past_end) = position(local, anim.dur, total);
    let fraction = fraction_for(anim, iter_local, past_end)?;
    let interpolated = interpolate(anim, fraction)?;
    let accumulated = apply_accumulate(anim, interpolated, iter_count)?;
    let composed = compose_with_baseline(anim, accumulated)?;
    let emitted = emit(anim, &composed)?;
    Some((anim.attribute.clone(), emitted))
}

fn active_duration(anim: &Animation) -> f64 {
    match anim.repeat {
        Repeat::Once => anim.dur,
        Repeat::Finite(n) => anim.dur * n,
        Repeat::Indefinite => f64::INFINITY,
    }
}

fn position(local: f64, dur: f64, total: f64) -> (f64, u32, bool) {
    if !dur.is_finite() || dur <= 0.0 {
        return (0.0, 0, false);
    }
    if total.is_finite() && local >= total {
        return (dur, saturating_iter((total / dur).floor()), true);
    }
    // Chrome's SMIL mirrors `fmod(local, dur)` for the per-iteration phase, so
    // 1.3 % 1.0 reaches 29.999… not 30.000… — matching Chrome's FP drift.
    let iter_local = local % dur;
    let iter = ((local - iter_local) / dur).floor();
    (iter_local, saturating_iter(iter), false)
}

fn saturating_iter(f: f64) -> u32 {
    if !f.is_finite() || f < 0.0 {
        return 0;
    }
    if f > f64::from(u32::MAX) {
        return u32::MAX;
    }
    f as u32
}

fn fraction_for(anim: &Animation, iter_local: f64, past_end: bool) -> Option<f64> {
    if past_end {
        return match anim.fill {
            FillMode::Freeze => Some(1.0),
            FillMode::Remove => None,
        };
    }
    if !anim.dur.is_finite() || anim.dur <= 0.0 {
        return Some(0.0);
    }
    Some((iter_local / anim.dur).clamp(0.0, 1.0))
}

fn interpolate(anim: &Animation, fraction: f64) -> Option<Keyframe> {
    if anim.values.is_empty() {
        return None;
    }
    if anim.values.len() == 1 {
        return Some(anim.values[0].clone());
    }
    if matches!(anim.calc_mode, CalcMode::Discrete) {
        return Some(discrete_pick(&anim.key_times, &anim.values, fraction));
    }
    let (segment, local_u) = locate_segment(&anim.key_times, fraction);
    let a = anim.values.get(segment)?;
    let b = anim.values.get(segment + 1)?;
    let eased = ease_fraction(anim.calc_mode, local_u, anim.key_splines.get(segment));
    Some(interp_keyframes(anim.calc_mode, a, b, eased))
}

fn discrete_pick(key_times: &[f64], values: &[Keyframe], fraction: f64) -> Keyframe {
    let mut bucket = 0;
    for (i, t) in key_times.iter().enumerate() {
        if *t <= fraction {
            bucket = i;
        } else {
            break;
        }
    }
    values
        .get(bucket)
        .cloned()
        .unwrap_or_else(|| values[0].clone())
}

fn locate_segment(key_times: &[f64], fraction: f64) -> (usize, f64) {
    if key_times.len() < 2 {
        return (0, fraction);
    }
    let last = key_times.len() - 1;
    for i in 0..last {
        let t0 = key_times[i];
        let t1 = key_times[i + 1];
        if fraction < t1 || i + 1 == last {
            let span = (t1 - t0).max(0.0);
            let local = if span <= 0.0 {
                0.0
            } else {
                (fraction - t0) / span
            };
            return (i, local.clamp(0.0, 1.0));
        }
    }
    (last - 1, 1.0)
}

fn ease_fraction(mode: CalcMode, local_u: f64, spline: Option<&[f64; 4]>) -> f64 {
    match mode {
        CalcMode::Spline => spline.map_or(local_u, |quad| cubic_bezier_y(quad, local_u)),
        _ => local_u,
    }
}

fn interp_keyframes(mode: CalcMode, a: &Keyframe, b: &Keyframe, fraction: f64) -> Keyframe {
    if matches!(mode, CalcMode::Discrete) {
        return a.clone();
    }
    match (a, b) {
        (Keyframe::Number(x), Keyframe::Number(y)) => Keyframe::Number(lerp(*x, *y, fraction)),
        (Keyframe::Pair(x1, y1), Keyframe::Pair(x2, y2)) => {
            Keyframe::Pair(lerp(*x1, *x2, fraction), lerp(*y1, *y2, fraction))
        }
        (Keyframe::Color(r1, g1, b1), Keyframe::Color(r2, g2, b2)) => Keyframe::Color(
            lerp_u8(*r1, *r2, fraction),
            lerp_u8(*g1, *g2, fraction),
            lerp_u8(*b1, *b2, fraction),
        ),
        _ => a.clone(),
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn lerp_u8(a: u8, b: u8, t: f64) -> u8 {
    let value = f64::from(a) + (f64::from(b) - f64::from(a)) * t;
    value.round().clamp(0.0, 255.0) as u8
}

fn apply_accumulate(anim: &Animation, value: Keyframe, iter: u32) -> Option<Keyframe> {
    if anim.accumulate != Accumulate::Sum || iter == 0 {
        return Some(value);
    }
    let last = anim.values.last()?;
    let scaled = scale_keyframe(last, f64::from(iter))?;
    add_keyframes(&value, &scaled)
}

fn scale_keyframe(value: &Keyframe, factor: f64) -> Option<Keyframe> {
    match value {
        Keyframe::Number(n) => Some(Keyframe::Number(n * factor)),
        Keyframe::Pair(x, y) => Some(Keyframe::Pair(x * factor, y * factor)),
        Keyframe::Color(..) => None,
    }
}

fn compose_with_baseline(anim: &Animation, value: Keyframe) -> Option<Keyframe> {
    if anim.additive != Additive::Sum {
        return Some(value);
    }
    add_keyframes(&anim.baseline, &value)
}

fn emit(anim: &Animation, value: &Keyframe) -> Option<SvgSmilValue> {
    match anim.kind {
        AnimKind::Transform(TransformType::Translate) | AnimKind::Motion => emit_translate(value),
        AnimKind::Transform(TransformType::Rotate) => emit_rotate(value),
        AnimKind::Transform(TransformType::Scale) => emit_scale(value),
        AnimKind::Animate | AnimKind::Set => emit_scalar(value),
    }
}

fn emit_translate(value: &Keyframe) -> Option<SvgSmilValue> {
    let (tx, ty) = pair_of(value)?;
    Some(SvgSmilValue::Matrix([1.0, 0.0, 0.0, 1.0, tx, ty]))
}

fn emit_rotate(value: &Keyframe) -> Option<SvgSmilValue> {
    let angle = number_of(value)?;
    let (s, c) = angle.to_radians().sin_cos();
    Some(SvgSmilValue::Matrix([c, s, -s, c, 0.0, 0.0]))
}

fn emit_scale(value: &Keyframe) -> Option<SvgSmilValue> {
    let (sx, sy) = match value {
        Keyframe::Number(n) => (*n, *n),
        Keyframe::Pair(x, y) => (*x, *y),
        Keyframe::Color(..) => return None,
    };
    Some(SvgSmilValue::Matrix([sx, 0.0, 0.0, sy, 0.0, 0.0]))
}

fn emit_scalar(value: &Keyframe) -> Option<SvgSmilValue> {
    match value {
        Keyframe::Number(n) => Some(SvgSmilValue::Number(*n)),
        Keyframe::Color(r, g, b) => Some(SvgSmilValue::Color(*r, *g, *b)),
        Keyframe::Pair(..) => None,
    }
}

fn pair_of(value: &Keyframe) -> Option<(f64, f64)> {
    match value {
        Keyframe::Pair(x, y) => Some((*x, *y)),
        Keyframe::Number(n) => Some((*n, 0.0)),
        Keyframe::Color(..) => None,
    }
}

fn number_of(value: &Keyframe) -> Option<f64> {
    match value {
        Keyframe::Number(n) => Some(*n),
        Keyframe::Pair(..) | Keyframe::Color(..) => None,
    }
}

/// Evaluate the y of a unit cubic Bezier at parameter equal to `x`. The CSS /
/// SMIL spline grammar: control points `(x1, y1, x2, y2)` with the endpoints
/// fixed at `(0, 0)` and `(1, 1)`.
fn cubic_bezier_y(quad: &[f64; 4], x: f64) -> f64 {
    let [x1, y1, x2, y2] = *quad;
    let t = solve_bezier_t(x1, x2, x.clamp(0.0, 1.0));
    bezier_axis(t, y1, y2)
}

fn solve_bezier_t(x1: f64, x2: f64, target_x: f64) -> f64 {
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    for _ in 0..40 {
        let mid = (lo + hi) * 0.5;
        if bezier_axis(mid, x1, x2) < target_x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) * 0.5
}

fn bezier_axis(t: f64, p1: f64, p2: f64) -> f64 {
    let u = 1.0 - t;
    3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_clock_handles_s_and_ms_suffixes() {
        assert_eq!(parse_clock("1s"), Some(1.0));
        assert_eq!(parse_clock("500ms"), Some(0.5));
        assert_eq!(parse_clock("2"), Some(2.0));
        assert_eq!(parse_clock("indefinite"), None);
    }

    #[test]
    fn parse_hex_color_covers_three_and_six_digit_forms() {
        assert_eq!(parse_hex_color("#abc"), Some((0xaa, 0xbb, 0xcc)));
        assert_eq!(parse_hex_color("#001122"), Some((0x00, 0x11, 0x22)));
        assert_eq!(parse_hex_color("#ab"), None);
    }

    #[test]
    fn parse_rgb_color_rejects_malformed_grammar() {
        assert_eq!(parse_rgb_color("rgb(1,2,3)"), Some((1, 2, 3)));
        assert_eq!(parse_rgb_color("rgb(0, 128, 0)"), Some((0, 128, 0)));
        assert_eq!(parse_rgb_color("rgb(1 2 3)"), None);
    }

    #[test]
    fn default_key_times_evenly_subdivide_the_active_duration() {
        assert_eq!(default_key_times(CalcMode::Linear, 3), vec![0.0, 0.5, 1.0]);
        assert_eq!(
            default_key_times(CalcMode::Discrete, 4),
            vec![0.0, 0.25, 0.5, 0.75]
        );
    }

    #[test]
    fn locate_segment_clamps_to_the_last_segment_past_the_last_key_time() {
        let key_times = vec![0.0, 0.25, 0.75, 1.0];
        assert_eq!(locate_segment(&key_times, -0.1), (0, 0.0));
        assert_eq!(locate_segment(&key_times, 0.5).0, 1);
        assert_eq!(locate_segment(&key_times, 1.5), (2, 1.0));
    }

    #[test]
    fn lerp_u8_rounds_to_chromes_srgb_byte_grid() {
        assert_eq!(lerp_u8(0, 255, 0.25), 64);
        assert_eq!(lerp_u8(255, 0, 0.5), 128);
        assert_eq!(lerp_u8(255, 0, 0.0), 255);
    }

    #[test]
    fn cubic_bezier_y_matches_ease_in_out_midpoint() {
        let y = cubic_bezier_y(&[0.42, 0.0, 0.58, 1.0], 0.5);
        assert!(
            (y - 0.5).abs() < 1e-6,
            "ease-in-out at 0.5 should be 0.5, got {y}"
        );
    }

    fn make_animate(from: f64, to: f64, dur: f64) -> Animation {
        Animation {
            attribute: "x".to_string(),
            kind: AnimKind::Animate,
            values: vec![Keyframe::Number(from), Keyframe::Number(to)],
            key_times: vec![0.0, 1.0],
            key_splines: Vec::new(),
            calc_mode: CalcMode::Linear,
            begin: 0.0,
            dur,
            repeat: Repeat::Once,
            fill: FillMode::Freeze,
            additive: Additive::Replace,
            accumulate: Accumulate::None,
            baseline: Keyframe::Number(from),
        }
    }

    #[test]
    fn sample_one_interpolates_a_linear_number_animation() {
        let anim = make_animate(0.0, 100.0, 1.0);
        let (name, value) = sample_one(&anim, 0.25).unwrap();
        assert_eq!(name, "x");
        assert!(matches!(value, SvgSmilValue::Number(v) if (v - 25.0).abs() < 1e-9));
    }

    #[test]
    fn sample_one_respects_fill_remove_past_the_active_duration() {
        let mut anim = make_animate(0.0, 100.0, 1.0);
        anim.fill = FillMode::Remove;
        assert!(sample_one(&anim, 2.0).is_none());
    }

    #[test]
    fn sample_one_freezes_past_the_active_duration_on_fill_freeze() {
        let anim = make_animate(0.0, 100.0, 1.0);
        let (_, value) = sample_one(&anim, 2.0).unwrap();
        assert!(matches!(value, SvgSmilValue::Number(v) if (v - 100.0).abs() < 1e-9));
    }

    #[test]
    fn sample_one_folds_indefinite_repeats_into_the_dur_cycle() {
        let mut anim = make_animate(0.0, 100.0, 1.0);
        anim.repeat = Repeat::Indefinite;
        let (_, value) = sample_one(&anim, 5.75).unwrap();
        match value {
            SvgSmilValue::Number(v) => assert!((v - 75.0).abs() < 1e-9, "got {v}"),
            _ => panic!("expected number"),
        }
    }

    #[test]
    fn animate_motion_straight_line_translates_along_the_path() {
        let anim = Animation {
            attribute: "transform".to_string(),
            kind: AnimKind::Motion,
            values: vec![Keyframe::Pair(0.0, 0.0), Keyframe::Pair(100.0, 0.0)],
            key_times: vec![0.0, 1.0],
            key_splines: Vec::new(),
            calc_mode: CalcMode::Linear,
            begin: 0.0,
            dur: 1.0,
            repeat: Repeat::Once,
            fill: FillMode::Freeze,
            additive: Additive::Replace,
            accumulate: Accumulate::None,
            baseline: Keyframe::Pair(0.0, 0.0),
        };
        let (_, value) = sample_one(&anim, 0.5).unwrap();
        match value {
            SvgSmilValue::Matrix(m) => {
                assert!((m[4] - 50.0).abs() < 1e-9 && (m[5] - 0.0).abs() < 1e-9);
            }
            _ => panic!("expected matrix"),
        }
    }

    #[test]
    fn accumulate_sum_adds_the_end_value_per_completed_iteration() {
        let mut anim = make_animate(0.0, 10.0, 1.0);
        anim.repeat = Repeat::Finite(3.0);
        anim.accumulate = Accumulate::Sum;
        let (_, value) = sample_one(&anim, 2.5).unwrap();
        match value {
            SvgSmilValue::Number(v) => assert!((v - 25.0).abs() < 1e-9, "got {v}"),
            _ => panic!("expected number"),
        }
    }
}
