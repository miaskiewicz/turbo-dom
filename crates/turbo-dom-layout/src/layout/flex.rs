//! Flex layout (Â§5.3, AC-5.6). `taffy` owns the flexbox math (direction, wrap,
//! grow/shrink/basis, justify/align, gap); we map CSS to `taffy::Style`, feed it
//! each item's measured size, read back rects, then re-lay each item's content at
//! its assigned width (Â§5.3 decision: taffy owns flex, the engine owns the rest).
//!
//! Content sizing: an item's main size comes from its `flex-basis`/`width` when
//! set, otherwise from a max-content measurement of its content (`natural_width`);
//! the cross size comes from laying the content out at the proposed width. The
//! item's typed padding, borders and margins remain with taffy until their containing
//! block is known. The measurement bridge converts native border boxes to taffy
//! content measurements without applying the frame twice.

use std::collections::HashMap;
#[path = "flex_tree.rs"]
mod native_tree;
use native_tree::Tree as TaffyTree;
#[path = "grid_capacity.rs"]
mod grid_capacity;

#[path = "grid_tracks.rs"]
mod grid_tracks;

#[path = "flex_frame.rs"]
mod frames;
#[path = "flex_positioned.rs"]
mod positioned;

use taffy::prelude::{FromLength, FromPercent, TaffyAuto, TaffyMaxContent, TaffyMinContent};
use taffy::style_helpers::{fr, line, minmax, percent, span};
use taffy::{
    AlignItems, AvailableSpace, Dimension, Display, FlexDirection, FlexWrap, GridPlacement,
    GridTrackRepetition, JustifyContent, Layout, LengthPercentage, LengthPercentageAuto, Line,
    MaxTrackSizingFunction, MinTrackSizingFunction, NodeId as TaffyId,
    NonRepeatedTrackSizingFunction, Position, Rect, Size, Style, TrackSizingFunction,
};

use crate::error::Diagnostics;
use crate::style::ComputedStyle;
use crate::text::FontRegistry;

use super::block::{self, Ctx};
use super::boxgen::{BoxKind, InlineItem, LayoutBox};
use super::fragment::Fragment;
use super::inline;
use super::value::{
    component_tokens as basis_tokens, parse_px, BoxSizing, BoxStyle, LengthPct, ResolveCtx,
    DEFAULT_FONT_SIZE,
};
use super::ImageCtx;

// --------------------------------------------------------------------------
// CSS -> taffy style mapping
// --------------------------------------------------------------------------

fn flex_direction(s: &ComputedStyle) -> FlexDirection {
    match s.get("flex-direction").unwrap_or("row").trim() {
        "row-reverse" => FlexDirection::RowReverse,
        "column" => FlexDirection::Column,
        "column-reverse" => FlexDirection::ColumnReverse,
        _ => FlexDirection::Row,
    }
}

fn flex_wrap(s: &ComputedStyle) -> FlexWrap {
    match s.get("flex-wrap").unwrap_or("nowrap").trim() {
        "wrap" => FlexWrap::Wrap,
        "wrap-reverse" => FlexWrap::WrapReverse,
        _ => FlexWrap::NoWrap,
    }
}

fn justify_content_value(v: &str) -> JustifyContent {
    match v.trim() {
        "flex-end" | "end" => JustifyContent::FlexEnd,
        "center" => JustifyContent::Center,
        "space-between" => JustifyContent::SpaceBetween,
        "space-around" => JustifyContent::SpaceAround,
        "space-evenly" => JustifyContent::SpaceEvenly,
        _ => JustifyContent::FlexStart,
    }
}

#[allow(clippy::unnecessary_wraps)] // keeps the Option/Result shape its call sites (and sibling helpers) share
fn justify_content(s: &ComputedStyle) -> Option<JustifyContent> {
    Some(justify_content_value(
        s.get("justify-content").unwrap_or("flex-start"),
    ))
}

/// A grid's `justify-content`, `None` when unset. Unlike flex (whose initial is
/// `flex-start`), CSS grid's initial `normal` acts as `stretch`: a single auto
/// column then fills the container so `justify-items` can center within it. Leaving
/// it `None` hands taffy that stretch default — forcing `FlexStart` instead pinned
/// google's home logo track to its content width at the left padding edge.
fn justify_content_grid(s: &ComputedStyle) -> Option<JustifyContent> {
    s.get("justify-content").map(|value| {
        if ["normal", "stretch"]
            .iter()
            .any(|name| value.trim().eq_ignore_ascii_case(name))
        {
            JustifyContent::Stretch
        } else {
            justify_content_value(value)
        }
    })
}

#[allow(clippy::unnecessary_wraps)] // keeps the Option/Result shape its call sites (and sibling helpers) share
fn align_items(s: &ComputedStyle) -> Option<AlignItems> {
    Some(match s.get("align-items").unwrap_or("stretch").trim() {
        "flex-start" | "start" => AlignItems::FlexStart,
        "flex-end" | "end" => AlignItems::FlexEnd,
        "center" => AlignItems::Center,
        "baseline" => AlignItems::Baseline,
        _ => AlignItems::Stretch,
    })
}

/// CSS `justify-items` (a grid's inline-axis item alignment) → taffy. A grid item
/// defaults to `stretch`; `center`/`start`/`end` instead shrink it to its content
/// and place it in the track. Flex has no `justify-items`, so this is grid-only
/// (google's home page centers its full-width-cell logo with `justify-items:center`
/// — without mapping it the 272px logo pinned to the cell's left/padding edge).
#[allow(clippy::unnecessary_wraps)] // keeps the Option/Result shape its call sites (and sibling helpers) share
fn justify_items(s: &ComputedStyle) -> Option<AlignItems> {
    Some(match s.get("justify-items").unwrap_or("stretch").trim() {
        "start" | "flex-start" | "left" => AlignItems::Start,
        "end" | "flex-end" | "right" => AlignItems::End,
        "center" => AlignItems::Center,
        _ => AlignItems::Stretch,
    })
}

/// CSS `justify-self` (a grid item's own inline-axis alignment, overriding the
/// container's `justify-items`). `None`/`auto` defers to the container. A non-stretch
/// value shrinks the item to its own (measured/explicit) inline size and places it in
/// the track — without mapping it a `width:80px; justify-self:center` cell inherited
/// the default `stretch` and filled its whole track instead of centering (google's
/// home logo cell).
fn justify_self(s: &ComputedStyle) -> Option<AlignItems> {
    match s.get("justify-self").map(str::trim) {
        None | Some("auto") => None,
        Some("start" | "flex-start" | "left") => Some(AlignItems::Start),
        Some("end" | "flex-end" | "right") => Some(AlignItems::End),
        Some("center") => Some(AlignItems::Center),
        Some(_) => Some(AlignItems::Stretch),
    }
}

/// A flex item's `align-self` (its own cross-axis alignment, overriding the
/// container's `align-items`), `None`/`auto` deferring to the container. Google's
/// search-bar "AI Mode" pill, the "Sign in" button and the two search buttons all
/// carry `align-self:center` with a fixed height — without it they inherited the
/// default `stretch`/top and rode the top edge of their taller row (the Sign-in pill
/// stretched to the header height and rendered as a circle).
fn align_self(s: &ComputedStyle) -> Option<AlignItems> {
    match s.get("align-self").map(str::trim) {
        None | Some("auto") => None,
        Some("flex-start" | "start") => Some(AlignItems::FlexStart),
        Some("flex-end" | "end") => Some(AlignItems::FlexEnd),
        Some("center") => Some(AlignItems::Center),
        Some("baseline") => Some(AlignItems::Baseline),
        Some(_) => Some(AlignItems::Stretch),
    }
}

/// One gap axis of the `gap` shorthand (`gap: <row> <column>`, CSS Box Alignment 3
/// §8.3): `column` picks the second value, defaulting to the first.
fn gap_shorthand(s: &ComputedStyle, column: bool) -> Option<f32> {
    let name = if column { "column-gap" } else { "row-gap" };
    let values = turbo_dom::rtdom::css_shorthand::expand_css("gap", s.get("gap")?)?;
    let value = values.into_iter().find(|value| value.name == name)?;
    parse_px(&value.value, DEFAULT_FONT_SIZE)
}

fn container_style(container: &LayoutBox, cw: f32, fs: f32, known_height: Option<f32>) -> Style {
    let s = &container.style;
    let bs = container.resolved(ResolveCtx {
        parent_font_size: fs,
        cb_width: cw,
    });
    let inset = match bs.box_sizing {
        BoxSizing::BorderBox => bs.padding.vertical() + bs.border.widths().vertical(),
        BoxSizing::ContentBox => 0.0,
    };
    // This Taffy root has no padding/border: native block layout already owns
    // that frame. Prefer its actual definite content height (including flexed or
    // percentage-resolved sizes), and convert declared constraints to this space.
    let container_h =
        known_height.map_or_else(|| dim(content_height(bs.height, inset)), Dimension::length);
    Style {
        display: Display::Flex,
        flex_direction: flex_direction(s),
        flex_wrap: flex_wrap(s),
        justify_content: justify_content(s),
        align_items: align_items(s),
        align_content: content_alignment(s),
        gap: Size {
            width: gap_axis(s, "column-gap"),
            height: gap_axis(s, "row-gap"),
        },
        // Carry the container's own `height` and `min/max-height` to taffy: a flex
        // box with only a `min-height` (a search bar's `min-height:50px`, a hero
        // banner) must not collapse to its content height. Width stays the given
        // content width.
        size: Size {
            width: Dimension::length(cw),
            height: container_h,
        },
        min_size: Size {
            width: Dimension::auto(),
            height: dim(content_height(bs.min_height, inset)),
        },
        max_size: Size {
            width: Dimension::auto(),
            height: dim(content_height(bs.max_height, inset)),
        },
        ..Default::default()
    }
}

fn flex_number(value: &str) -> Option<f32> {
    value
        .trim()
        .parse::<f32>()
        .ok()
        .or_else(|| {
            super::value::parse_calculated_number(value).map(|number| number.max(0.0) as f32)
        })
        .filter(|number| number.is_finite() && *number >= 0.0)
        .map(|number| if number == 0.0 { 0.0 } else { number })
}

fn num(s: &ComputedStyle, prop: &str, default: f32) -> f32 {
    s.get(prop).and_then(flex_number).unwrap_or(default)
}

/// The `(flex-grow, flex-shrink)` implied by the `flex` shorthand, so a `flex:1`
/// item grows to fill without an explicit `flex-grow` longhand (google's search box
/// input `flex:1` collapsed, cramming its trailing icons to the left). Defaults to
/// the CSS initial `(0, 1)`; the explicit longhands still override in `item_style`.
fn flex_grow_shrink(s: &ComputedStyle) -> (f32, f32) {
    let Some(v) = s.get("flex") else {
        return (0.0, 1.0);
    };
    match v.trim() {
        "none" => (0.0, 0.0),
        "auto" => (1.0, 1.0),
        "initial" => (0.0, 1.0),
        // `<grow> [<shrink>] [<basis>]`: the leading unitless numbers are grow/shrink
        // (a `<basis>` length/% carries a unit and is skipped by the number parse).
        rest => {
            let nums: Vec<f32> = basis_tokens(rest)
                .into_iter()
                .filter_map(flex_number)
                .collect();
            (
                nums.first().copied().unwrap_or(1.0),
                nums.get(1).copied().unwrap_or(1.0),
            )
        }
    }
}

/// A flex item's main-size basis. `flex-basis:auto` (the initial value) defers to
/// the item's main size `main` — its `width` in a row, its `height` in a column
/// (miaskiewicz/turbo-dom#86) — without that fallback a `width:100%` flex item (e.g.
/// Wikipedia's `.mw-header`, a `width:100%` grid that is itself a flex child)
/// shrink-wrapped to its content instead of filling the row.
fn item_basis(s: &ComputedStyle, main: LengthPct, fs: f32) -> Dimension {
    match s.get("flex-basis").map(str::trim) {
        // No `flex-basis` longhand: the basis may still live in the `flex`
        // shorthand's third component (`flex: 0 0 60px`), which the grow/shrink
        // parse skips. Fall back to it before defaulting to the main size.
        None => flex_shorthand_basis(s, fs).unwrap_or_else(|| dim(main)),
        Some("auto") => dim(main),
        Some("content") => Dimension::auto(),
        Some(b) => parse_basis(b, fs).unwrap_or_else(|| dim(main)),
    }
}

/// The `<basis>` component of the `flex` shorthand (`flex: <grow> <shrink>?
/// <basis>?`), or `None` when the shorthand is absent or carries no basis:
/// `none`→`auto`, a length/`%` token→that size, `content`→content, a bare
/// number-only shorthand (`flex: 1`)→`0` (the CSS `flex: 1` == `1 1 0%`), and
/// an explicit `auto` token→`None` so the caller falls back to `width`.
fn flex_shorthand_basis(s: &ComputedStyle, fs: f32) -> Option<Dimension> {
    let v = s.get("flex").map(str::trim)?;
    if matches!(v, "none" | "initial") {
        return None;
    }
    let mut saw_token = false;
    for tok in basis_tokens(v) {
        saw_token = true;
        match token_basis(tok, fs) {
            TokenBasis::DeferToWidth => return None,
            TokenBasis::Skip => {}
            TokenBasis::Basis(d) => return Some(d),
        }
    }
    // A numbers-only shorthand (`flex: 1`, `flex: 2 0`) has an implied `0` basis.
    saw_token.then(|| Dimension::percent(0.0))
}

/// One `flex`-shorthand token's role in basis resolution.
enum TokenBasis {
    /// A bare number — grow/shrink, not the basis.
    Skip,
    /// An explicit `auto` — basis defers to `width`.
    DeferToWidth,
    /// A length/`%`/`content` basis.
    Basis(Dimension),
}

fn token_basis(tok: &str, fs: f32) -> TokenBasis {
    if tok == "auto" {
        return TokenBasis::DeferToWidth;
    }
    if tok.parse::<f32>().is_ok() {
        return TokenBasis::Skip; // a bare number is grow/shrink
    }
    match parse_basis(tok, fs) {
        Some(d) => TokenBasis::Basis(d),
        None => TokenBasis::Skip,
    }
}

/// Parse a single `flex-basis`/basis token (`60px`, `50%`, `content`) into a taffy
/// [`Dimension`]; `None` for `auto`/unparsable (caller falls back to `width`).
fn parse_basis(b: &str, fs: f32) -> Option<Dimension> {
    if b == "content" {
        return Some(Dimension::auto());
    }
    if let Some(px) = parse_px(b, fs) {
        return Some(Dimension::length(px));
    }
    super::value::parse_length_pct(b, fs).map(dim)
}

/// A flex (or grid: `column` false) item's taffy style; `column`: the container's main
/// axis is vertical.
fn item_style(item: &LayoutBox, bs: &BoxStyle, fs: f32, column: bool) -> Style {
    let s = &item.style;
    // A `position:absolute`/`fixed` child is out of flow: taffy must NOT treat it as
    // a flex item (else `align-items:stretch` in a column flex fills it to the
    // container width, ignoring its own width â the Codex radio's absolute icon blew
    // up from 18px to the whole row). Mark it absolute so taffy sizes it from its
    // width/height + insets and excludes it from the flex line.
    if bs.position.is_out_of_flow() {
        return Style {
            position: Position::Absolute,
            inset: abs_item_inset(bs),
            size: item_size(bs),
            ..Default::default()
        };
    }
    let (grow, shrink) = flex_grow_shrink(s);
    let main = if column { bs.height } else { bs.width };
    Style {
        flex_grow: num(s, "flex-grow", grow),
        flex_shrink: num(s, "flex-shrink", shrink),
        flex_basis: item_basis(s, main, fs),
        align_self: align_self(s),
        // A flex item's own `min/max` sizes and explicit cross-axis size (`height` in a
        // row, `width` in a column) must reach taffy — else an item whose height is only
        // a `min-height` collapses, and a column item stretches over its `width`.
        // Preferred width also caps the automatic minimum; flex-basis still drives flexing.
        size: Size {
            width: dim(bs.width),
            height: if column {
                Dimension::auto()
            } else {
                dim(bs.height)
            },
        },
        min_size: Size {
            width: dim(bs.min_width),
            height: dim(bs.min_height),
        },
        max_size: Size {
            width: dim(bs.max_width),
            height: dim(bs.max_height),
        },
        ..Default::default()
    }
}

/// A `LengthPct` â taffy `Dimension` (`auto` when not a fixed/percentage length).
fn dim(lp: LengthPct) -> Dimension {
    match lp {
        LengthPct::Px(v) => Dimension::length(v),
        LengthPct::Pct(p) => Dimension::percent(p / 100.0),
        LengthPct::Calc { pct, px } => Dimension::calc(native_tree::calc(pct, px)),
        LengthPct::Auto => Dimension::auto(),
    }
}

/// The width/height of an out-of-flow flex child as a taffy `Size`.
fn item_size(bs: &BoxStyle) -> Size<Dimension> {
    Size {
        width: dim(bs.width),
        height: dim(bs.height),
    }
}

/// The `inset` (top/right/bottom/left) of an out-of-flow flex child; `auto` edges
/// let taffy keep the item at its static position on that axis.
fn item_inset(bs: &BoxStyle) -> Rect<LengthPercentageAuto> {
    let edge = |lp: LengthPct| match lp {
        LengthPct::Px(v) => LengthPercentageAuto::length(v),
        LengthPct::Pct(p) => LengthPercentageAuto::percent(p / 100.0),
        LengthPct::Calc { pct, px } => LengthPercentageAuto::calc(native_tree::calc(pct, px)),
        LengthPct::Auto => LengthPercentageAuto::auto(),
    };
    Rect {
        left: edge(bs.inset_left),
        right: edge(bs.inset_right),
        top: edge(bs.inset_top),
        bottom: edge(bs.inset_bottom),
    }
}

/// The inset for an absolutely-positioned flex child, but with a fully-`auto`
/// horizontal axis anchored to the start (`left: 0`) — its STATIC in-flow origin —
/// instead of letting taffy CENTER it via the container's `justify-content`. Google's
/// "AI Mode" pill absolutely-positions its sparkle icon with no insets; centered on
/// the main axis it printed over the label. The (cross) vertical axis is left `auto`
/// so `align-items` still centers it; an explicit inset on either edge is kept.
fn abs_item_inset(bs: &BoxStyle) -> Rect<LengthPercentageAuto> {
    let mut inset = item_inset(bs);
    if bs.inset_left == LengthPct::Auto && bs.inset_right == LengthPct::Auto {
        inset.left = LengthPercentageAuto::length(0.0);
    }
    inset
}

// --------------------------------------------------------------------------
// content measurement
// --------------------------------------------------------------------------

/// The max-content width contributed by an inline run's atomic items
/// (`inline-block`/replaced boxes). `build_runs` keeps only text pieces, so a line
/// whose content is an atomic measured 0 — google's footer wraps its "Settings"
/// link in an `inline-block` button, and that whole footer cell collapsed and its
/// text overflowed past the viewport. Atomics sit inline (side by side), so their
/// natural widths sum, like the text runs they share the line with.
fn atomics_natural(items: &[InlineItem], fonts: &FontRegistry) -> f32 {
    items
        .iter()
        .filter_map(|it| match it {
            InlineItem::Atomic(b) if !b.out_of_flow() => {
                Some(margin_box(b, natural_width(b, fonts)))
            }
            _ => None,
        })
        .sum()
}

/// The inline boxes' own horizontal margins, borders and padding in a run laid on one
/// line (miaskiewicz/turbo-dom#244): each start boundary carries the edges its fragment
/// keeps ([`crate::ComputedStyle::inline_fragment_style`] zeroes a split side).
fn inline_edges_natural(items: &[InlineItem], fs: f32) -> f32 {
    items
        .iter()
        .filter_map(|it| match it {
            InlineItem::Boundary {
                style, start: true, ..
            } => {
                let used = super::value::resolve_box_style(
                    style,
                    ResolveCtx {
                        parent_font_size: fs,
                        cb_width: 0.0,
                    },
                );
                Some(
                    used.margin.left
                        + used.margin.right
                        + used.padding.horizontal()
                        + used.border.widths().horizontal(),
                )
            }
            _ => None,
        })
        .sum()
}

fn lines_natural(
    items: &[InlineItem],
    fs: f32,
    fonts: &FontRegistry,
    original: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
    policy: (bool, Option<f32>),
) -> f32 {
    // A forced break (`<br>`) ends a line: the max-content width is the widest line's
    // (Chrome 156: `sticky-inline-inline-block-*`, miaskiewicz/turbo-dom#295).
    items
        .split(|item| matches!(item, InlineItem::LineBreak | InlineItem::SourceBreak { .. }))
        .map(|line| line_natural(line, fs, fonts, original, policy))
        .fold(0.0, f32::max)
}

/// The max-content width of one forced line of inline items.
fn line_natural(
    items: &[InlineItem],
    fs: f32,
    fonts: &FontRegistry,
    original: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
    (html_metrics, scale): (bool, Option<f32>),
) -> f32 {
    let runs = block::build_runs(items, fs, 0.0, fonts);
    let mut scratch = Diagnostics::default();
    // The legacy PDF path rounds max-content width UP: a shrink-wrapped fractional width
    // and then re-laid at that width can't fit the fractional last glyph, so the run
    // wraps a word onto a second line even though it "fit" the measurement (nike's
    // "Find a Store" utility links, google's footer). A whole-pixel max-content leaves
    // room for the rounding.
    let text = inline::measure_runs_with_units(
        &runs,
        fonts,
        f32::MAX,
        &mut scratch,
        original,
        (html_metrics, scale),
    );
    let text = if html_metrics { text } else { text.ceil() };
    text + atomics_natural(items, fonts) + inline_edges_natural(items, fs)
}

/// The widest in-flow child's max-content contribution: its margin box
/// (miaskiewicz/turbo-dom#79); out-of-flow children contribute nothing (#84).
fn kids_natural(kids: &[LayoutBox], fonts: &FontRegistry) -> f32 {
    in_flow(kids)
        .map(|k| margin_box(k, natural_width(k, fonts)))
        .fold(0.0_f32, f32::max)
}

/// A block container's max-content width (miaskiewicz/turbo-dom#85): consecutive floats
/// sit side by side, so their margin boxes add up (per side, a `clear` closing the side's
/// run); an in-flow block ends the run, and one that avoids floats (a formatting-context
/// root) sits beside it (its contribution adds the run). Otherwise the widest margin box.
fn block_natural(kids: &[LayoutBox], fonts: &FontRegistry) -> f32 {
    let mut run = FloatRun::default();
    for k in in_flow(kids) {
        let w = margin_box(k, natural_width(k, fonts));
        run.clear(clear_sides(k));
        if k.floated() {
            run.float(super::value::float_of(&k.style), w);
        } else {
            run.block(w, block::avoids_floats(k));
        }
    }
    run.end()
}

/// The `clear` sides of a box: (left, right).
fn clear_sides(k: &LayoutBox) -> (bool, bool) {
    match k.style.get("clear").map(str::trim) {
        Some("both") => (true, true),
        Some("left") => (true, false),
        Some("right") => (false, true),
        _ => (false, false),
    }
}

/// [`block_natural`]'s running state: the widest line so far and the current run of
/// floats on each side.
#[derive(Default)]
struct FloatRun {
    widest: f32,
    left: f32,
    right: f32,
}

impl FloatRun {
    /// A `clear` ends the cleared sides' runs.
    fn clear(&mut self, (left, right): (bool, bool)) {
        if left || right {
            self.widest = self.widest.max(self.left + self.right);
        }
        if left {
            self.left = 0.0;
        }
        if right {
            self.right = 0.0;
        }
    }

    /// A float of margin-box width `w` joins its side's run.
    fn float(&mut self, side: super::value::Float, w: f32) {
        match side {
            super::value::Float::Right => self.right += w,
            _ => self.left += w,
        }
    }

    /// An in-flow block of margin-box width `w` ends the run; one that avoids floats
    /// (`beside`) sits beside it.
    fn block(&mut self, w: f32, beside: bool) {
        let floats = self.left + self.right;
        let line = if beside { w + floats } else { w };
        self.widest = self.widest.max(floats).max(line);
        (self.left, self.right) = (0.0, 0.0);
    }

    fn end(&self) -> f32 {
        self.widest.max(self.left + self.right)
    }
}

/// The in-flow children of a box: absolutely positioned and fixed ones are out of flow
/// and add nothing to its intrinsic widths (miaskiewicz/turbo-dom#84).
fn in_flow(kids: &[LayoutBox]) -> impl Iterator<Item = &LayoutBox> {
    kids.iter().filter(|k| !k.out_of_flow())
}

/// A child's intrinsic size contribution: its border-box width `w` plus its horizontal
/// margins — signed (a negative margin shrinks it), `%` and `auto` margins counting 0
/// (resolved against no width), as Chrome 156 sizes floats, `width: auto` positioned and
/// inline-block boxes and table cells (miaskiewicz/turbo-dom#79). The caller's fold
/// floors the result at 0.
fn margin_box(k: &LayoutBox, w: f32) -> f32 {
    let bs = k.resolved(ResolveCtx {
        parent_font_size: DEFAULT_FONT_SIZE,
        cb_width: 0.0,
    });
    w + bs.margin.left + bs.margin.right
}

/// Max-content width of a flex container. A **row** flex lays its items side by
/// side, so its max-content is the SUM of the items' widths plus the column gaps
/// (not the widest item, as for block/column) â otherwise a shrink-to-fit row flex
/// collapses to one item's width and its children wrap/stack (Wikipedia's centered
/// header did exactly this). A **column** flex stacks, so max = widest item.
fn flex_natural(kids: &[LayoutBox], s: &ComputedStyle, fonts: &FontRegistry) -> f32 {
    if matches!(
        flex_direction(s),
        FlexDirection::Row | FlexDirection::RowReverse
    ) {
        let gap = s
            .get("column-gap")
            .or_else(|| s.get("gap"))
            .and_then(|v| parse_px(v, DEFAULT_FONT_SIZE))
            .unwrap_or(0.0);
        // Each item contributes its border-box natural width PLUS its horizontal
        // margins â the items are laid side by side including those margins, so
        // omitting them undersizes the row and its children overflow (Wikipedia's
        // page-action tabs are margin-spaced; the row measured short and "View
        // history" spilled past the toolbar into the next column).
        let sum: f32 = in_flow(kids)
            .map(|k| natural_width(k, fonts) + item_hmargin(k))
            .sum();
        sum + gap * in_flow(kids).count().saturating_sub(1) as f32
    } else {
        kids_natural(kids, fonts)
    }
}

/// A grid's max-content width: its explicit `grid-template-columns` when every track
/// is a `px` length (their sum plus the column gaps; miaskiewicz/turbo-dom#53, an
/// `inline-grid` shrinks to it), else its widest item (one implicit column).
fn grid_natural(kids: &[LayoutBox], s: &ComputedStyle, fonts: &FontRegistry) -> f32 {
    let tracks: Option<Vec<f32>> = s.get("grid-template-columns").and_then(|columns| {
        columns
            .split_whitespace()
            .map(|track| parse_px(track, DEFAULT_FONT_SIZE))
            .collect()
    });
    let Some(tracks) = tracks.filter(|tracks| !tracks.is_empty()) else {
        return kids_natural(kids, fonts);
    };
    let gap = s
        .get("column-gap")
        .or_else(|| s.get("gap").and_then(|gap| gap.split_whitespace().last()))
        .and_then(|v| parse_px(v, DEFAULT_FONT_SIZE))
        .unwrap_or(0.0);
    tracks.iter().sum::<f32>() + gap * (tracks.len() - 1) as f32
}

/// The item's positive horizontal margins (px), which sit between it and its flex
/// siblings. Negative/auto margins contribute nothing to the intrinsic width.
fn item_hmargin(k: &LayoutBox) -> f32 {
    let bs = k.resolved(ResolveCtx {
        parent_font_size: DEFAULT_FONT_SIZE,
        cb_width: 0.0,
    });
    bs.margin.left.max(0.0) + bs.margin.right.max(0.0)
}

/// A box's border-box width `w`, widened for a table wrapper box to its widest caption's
/// min-content (miaskiewicz/turbo-dom#51).
fn caption_floored(lb: &LayoutBox, w: f32, fonts: &FontRegistry) -> f32 {
    match &lb.kind {
        BoxKind::Table(items) => super::table::caption_min(items, fonts).map_or(w, |c| w.max(c)),
        _ => w,
    }
}

/// Seed only a text leaf's existing numeric caches. Wrappers retain their own
/// ordinary sizing arithmetic; no prepared data survives a query or policy change.
pub(crate) fn prepare_text_intrinsics(lb: &LayoutBox, fonts: &FontRegistry) {
    if !lb.intrinsic_widths_uncached() || lb.out_of_flow() {
        return;
    }
    let bs = lb.resolved(ResolveCtx {
        parent_font_size: DEFAULT_FONT_SIZE,
        cb_width: 0.0,
    });
    if matches!(bs.width, LengthPct::Px(_)) || lb.containment().width {
        return;
    }
    if lb.is_replaced() || (lb.orthogonal_root && lb.writing_root) {
        return;
    }
    match &lb.kind {
        BoxKind::Block(children) if children.len() == 1 => {
            prepare_text_intrinsics(&children[0], fonts);
        }
        BoxKind::Lines(items) if items.iter().all(|i| matches!(i, InlineItem::Text { .. })) => {
            prepare_lines_intrinsics(
                lb,
                items,
                bs.font_size,
                fonts,
                bs.padding.horizontal() + bs.border.widths().horizontal(),
            );
        }
        _ => {}
    }
}

fn prepare_lines_intrinsics(
    lb: &LayoutBox,
    items: &[InlineItem],
    font_size: f32,
    fonts: &FontRegistry,
    frame: f32,
) {
    let runs = block::build_runs(items, font_size, 0.0, fonts);
    let html = lb.uses_html_font_metrics();
    let (max, min) = inline::measure_intrinsic_pair(
        &runs,
        fonts,
        lb.original_units().as_deref(),
        (html, lb.native_scale()),
    );
    let max = if html { max } else { max.ceil() };
    lb.seed_intrinsic_widths(max.max(0.0) + frame, min.max(0.0) + frame);
}

pub(crate) fn natural_width(lb: &LayoutBox, fonts: &FontRegistry) -> f32 {
    crate::hot!("layout.natural_width");
    lb.natural_cached(|| {
        let bs = lb.resolved(ResolveCtx {
            parent_font_size: DEFAULT_FONT_SIZE,
            cb_width: 0.0,
        });
        let frame = bs.padding.horizontal() + bs.border.widths().horizontal();
        if let LengthPct::Px(w) = bs.width {
            return caption_floored(lb, block::to_border(w, bs.box_sizing, frame), fonts);
        }
        intrinsic_natural_width(lb, &bs, fonts)
    })
}

fn intrinsic_natural_width(lb: &LayoutBox, bs: &BoxStyle, fonts: &FontRegistry) -> f32 {
    let frame = bs.padding.horizontal() + bs.border.widths().horizontal();
    if lb.containment().width {
        // Size containment (miaskiewicz/turbo-dom#265): sized as if empty.
        return frame;
    }
    if lb.orthogonal_root && lb.writing_root {
        return super::writing::orthogonal_extent(lb, fonts);
    }
    // A replaced `<img>`: its intrinsic width (stamped from the resolver before
    // layout) â so a `<div>` wrapping a logo measures the image, not 0.
    if let Some(iw) = lb.intrinsic_w() {
        return replaced_natural(lb, bs, iw) + frame;
    }
    let inner = match &lb.kind {
        BoxKind::Lines(items) => lines_natural(
            items,
            bs.font_size,
            fonts,
            lb.original_units().as_deref(),
            (lb.uses_html_font_metrics(), lb.native_scale()),
        ),
        BoxKind::Flex(k) => flex_natural(k, &lb.style, fonts),
        // A table's max-content: its columns side by side plus border-spacing
        // (miaskiewicz/turbo-dom#28 item 4), not its widest row group.
        BoxKind::Table(k) => super::table::max_content_width(k, &lb.style, fonts),
        BoxKind::Grid(k) => grid_natural(k, &lb.style, fonts),
        BoxKind::Block(k) => block_natural(k, fonts),
        BoxKind::Marker(_) => 0.0,
    };
    inner + frame
}

/// A replaced box's max-content (content-box) width from its intrinsic width `iw`: a
/// fixed `height` transfers through the intrinsic aspect ratio when the box has one
/// (an image, a canvas, a loaded poster; not an iframe or a media default box). In a vertical space
/// this is how a fixed physical `width` sizes the line (miaskiewicz/turbo-dom#252).
fn replaced_natural(lb: &LayoutBox, bs: &super::value::BoxStyle, iw: f32) -> f32 {
    let ratio = lb.image.as_ref().is_some_and(|source| {
        source.media != super::boxgen::Media::Viewport || !source.unloaded.get()
    }) && !lb.native_iframe();
    match (bs.height, lb.intrinsic_h()) {
        (LengthPct::Px(h), Some(ih)) if ratio && ih > 0.0 => {
            let h = match bs.box_sizing {
                super::value::BoxSizing::BorderBox => {
                    (h - bs.padding.vertical() - bs.border.widths().vertical()).max(0.0)
                }
                super::value::BoxSizing::ContentBox => h,
            };
            h * iw / ih
        }
        _ => iw,
    }
}

/// The widest single unbreakable piece (max word / longest line at zero available
/// width) of an inline run â the text's min-content width.
fn lines_min(
    items: &[InlineItem],
    fs: f32,
    fonts: &FontRegistry,
    original: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
    (html_metrics, scale): (bool, Option<f32>),
) -> f32 {
    let runs = block::build_runs(items, fs, 0.0, fonts);
    let mut scratch = Diagnostics::default();
    let text = inline::measure_runs_with_units(
        &runs,
        fonts,
        0.0,
        &mut scratch,
        original,
        (html_metrics, scale),
    );
    // An atomic doesn't break, so it contributes its own min-content; the line can
    // wrap between pieces, so its min-content is the widest single piece.
    let atom = items
        .iter()
        .filter_map(|it| match it {
            InlineItem::Atomic(b) if !b.out_of_flow() => {
                Some(margin_box(b, min_content_width(b, fonts)))
            }
            _ => None,
        })
        .fold(0.0_f32, f32::max);
    text.max(atom)
}

fn cyclic_length(value: LengthPct) -> bool {
    match value {
        LengthPct::Pct(_) => true,
        LengthPct::Calc { pct, .. } => pct != 0.0,
        _ => false,
    }
}

/// The min-content contribution: text wraps to its widest word; cyclic
/// replaced percentages compress; containers use their widest child's minimum.
pub(crate) fn min_content_width(lb: &LayoutBox, fonts: &FontRegistry) -> f32 {
    lb.min_content_cached(|| {
        let bs = lb.resolved(ResolveCtx {
            parent_font_size: DEFAULT_FONT_SIZE,
            cb_width: 0.0,
        });
        let frame = bs.padding.horizontal() + bs.border.widths().horizontal();
        if let Some(width) = cyclic_replaced_minimum(lb, &bs, fonts) {
            return width;
        }
        if let LengthPct::Px(w) = bs.width {
            return caption_floored(lb, block::to_border(w, bs.box_sizing, frame), fonts);
        }
        intrinsic_min_content_width(lb, &bs, fonts)
    })
}

// Content measurement excludes this box's preferred width. Descendants still
// contribute their own sizes, and the flex algorithm applies the specified cap.
fn intrinsic_min_content_width(lb: &LayoutBox, bs: &BoxStyle, fonts: &FontRegistry) -> f32 {
    #[cfg(test)]
    coverage_tests::INTRINSIC_CALLS.with(|count| count.set(count.get() + 1));
    let frame = bs.padding.horizontal() + bs.border.widths().horizontal();
    if lb.containment().width {
        // Size containment (miaskiewicz/turbo-dom#265): sized as if empty.
        return frame;
    }
    // orthogonal_root implies writing_root; copies preserve both.
    // prepare_root only clears orthogonal_root.
    if lb.is_replaced() || lb.orthogonal_root {
        // A replaced image: its intrinsic / declared size; an orthogonal root: its
        // laid-out block size.
        return natural_width(lb, fonts);
    }
    let inner = match &lb.kind {
        BoxKind::Lines(items) => lines_min(
            items,
            bs.font_size,
            fonts,
            lb.original_units().as_deref(),
            (lb.uses_html_font_metrics(), lb.native_scale()),
        ),
        BoxKind::Table(k) => super::table::min_content_width(k, &lb.style, fonts),
        BoxKind::Flex(k) | BoxKind::Block(k) | BoxKind::Grid(k) => in_flow(k)
            .map(|c| margin_box(c, min_content_width(c, fonts)))
            .fold(0.0_f32, f32::max),
        BoxKind::Marker(_) => 0.0,
    };
    inner + frame
}

/// Cyclic preferred/max percentages compress a replaced min-content contribution
/// (CSS Sizing §5.2.1), while its max-content size keeps the natural dimensions.
fn cyclic_replaced_minimum(lb: &LayoutBox, bs: &BoxStyle, fonts: &FontRegistry) -> Option<f32> {
    if !lb.is_replaced() || !(cyclic_length(bs.width) || cyclic_length(bs.max_width)) {
        return None;
    }
    let frame = bs.padding.horizontal() + bs.border.widths().horizontal();
    let border = |value| block::to_border(value, bs.box_sizing, frame).max(frame);
    let mut width = if cyclic_length(bs.width) {
        border(bs.width.resolve(0.0).unwrap())
    } else {
        natural_width(lb, fonts)
    };
    if cyclic_length(bs.max_width) {
        width = width.min(border(bs.max_width.resolve(0.0).unwrap()));
    }
    let minimum = border(bs.min_width.resolve(0.0).unwrap_or(0.0));
    Some(
        width
            .max(minimum)
            .max(transferred_replaced_minimum(lb, bs, frame)),
    )
}

fn transferred_replaced_minimum(lb: &LayoutBox, bs: &BoxStyle, frame: f32) -> f32 {
    let ratio = bs.aspect_ratio.or_else(|| {
        let (width, height) = (lb.intrinsic_w()?, lb.intrinsic_h()?);
        (height > 0.0).then_some(width / height)
    });
    let height = bs.min_height.resolve(0.0).unwrap_or(0.0);
    let content = match bs.box_sizing {
        BoxSizing::BorderBox => height - bs.padding.vertical() - bs.border.widths().vertical(),
        BoxSizing::ContentBox => height,
    };
    content.max(0.0) * ratio.unwrap_or(0.0) + frame
}

// Only fixed, physical horizontal frames can supply this lower bound.
fn fixed_minimum_frame(item: &LayoutBox, style: &BoxStyle) -> bool {
    !item.orthogonal_root
        && matches!(item.style.get("writing-mode"), None | Some("horizontal-tb"))
        && matches!(
            item.style.get("visibility"),
            None | Some("visible" | "hidden")
        )
        && ["padding", "margin"].into_iter().all(|name| {
            super::value::edge_lengths(&item.style, name, style.font_size)
                .into_iter()
                .all(|edge| matches!(edge, LengthPct::Px(value) if value.is_finite()))
        })
}

fn forced_minimum_part(item: &LayoutBox) -> Option<f32> {
    let style = item.resolved(ResolveCtx {
        parent_font_size: DEFAULT_FONT_SIZE,
        cb_width: 0.0,
    });
    if !fixed_minimum_frame(item, &style) {
        return None;
    }
    let LengthPct::Px(minimum) = style.min_width else {
        return None;
    };
    if !minimum.is_finite() || minimum < 0.0 {
        return None;
    }
    let frame = style.padding.horizontal() + style.border.widths().horizontal();
    let part = block::to_border(minimum, style.box_sizing, frame).max(frame)
        + style.margin.left
        + style.margin.right;
    part.is_finite().then_some(part)
}

fn fixed_minimum_gap(style: &ComputedStyle) -> Option<f32> {
    let gap = match style.get("column-gap") {
        Some("normal") => 0.0,
        Some(value) => parse_px(value, DEFAULT_FONT_SIZE)?,
        None if style.get("gap").is_some() => gap_shorthand(style, true)?,
        None => 0.0,
    };
    (gap.is_finite() && gap >= 0.0).then_some(gap)
}

// A nowrap row cannot compress its items below their forced border-box minima.
// This is a lower bound, not a general flex intrinsic-size algorithm.
fn forced_row_minimum(item: &LayoutBox, style: &BoxStyle) -> Option<f32> {
    let BoxKind::Flex(children) = &item.kind else {
        return None;
    };
    if item.containment().width
        || !fixed_minimum_frame(item, style)
        || !matches!(
            item.style.get("flex-direction"),
            None | Some("row" | "row-reverse")
        )
        || !matches!(item.style.get("flex-wrap"), None | Some("nowrap"))
    {
        return None;
    }
    let gap = fixed_minimum_gap(&item.style)?;
    let (count, sum) = in_flow(children).try_fold((0_usize, 0.0_f32), |(count, sum), child| {
        let sum = sum + forced_minimum_part(child)?;
        sum.is_finite().then_some((count + 1, sum))
    })?;
    if count == 0 {
        return None;
    }
    let frame = style.padding.horizontal() + style.border.widths().horizontal();
    let minimum = (sum + gap * (count - 1) as f32).max(0.0) + frame;
    minimum.is_finite().then_some(minimum)
}

fn row_min_content_width(item: &LayoutBox, fonts: &FontRegistry) -> f32 {
    // Replaced boxes retain cyclic-percentage compression before content caching.
    if item.is_replaced() || item.form_control().is_some() {
        return min_content_width(item, fonts);
    }
    item.row_min_content_cached(|| {
        let bs = item.resolved(ResolveCtx {
            parent_font_size: DEFAULT_FONT_SIZE,
            cb_width: 0.0,
        });
        if matches!(bs.width, LengthPct::Px(_)) {
            let content = intrinsic_min_content_width(item, &bs, fonts);
            forced_row_minimum(item, &bs).map_or(content, |minimum| content.max(minimum))
        } else {
            min_content_width(item, fonts)
        }
    })
}

// A specified row iframe has a content-size probe, not a cyclic contribution.
// Taffy applies min/max using its real containing-block basis after this callback.
fn iframe_row_minimum(
    item: &LayoutBox,
    style: &BoxStyle,
    probe: (Option<f32>, AvailableSpace, bool),
) -> Option<f32> {
    if !matches!(probe, (None, AvailableSpace::MinContent, true)) || !item.native_iframe() {
        return None;
    }
    let LengthPct::Px(width) = style.width else {
        return None;
    };
    let frame = style.padding.horizontal() + style.border.widths().horizontal();
    Some(block::to_border(width, style.box_sizing, frame).max(frame))
}

fn measure_width(
    known: Option<f32>,
    avail: AvailableSpace,
    item: &LayoutBox,
    fonts: &FontRegistry,
    row: bool,
) -> f32 {
    match (known, avail) {
        (Some(w), _) => w,
        // Cross-axis width sizing: max-content capped by the offer, NOT the full offer
        // (returning the offer made an align-items:center item fill and never center
        // — a logo column left-aligned; taffy stretches for align:stretch itself).
        (None, AvailableSpace::Definite(w)) => natural_width(item, fonts).min(w),
        (None, AvailableSpace::MinContent) if row => row_min_content_width(item, fonts),
        (None, AvailableSpace::MinContent) => min_content_width(item, fonts),
        (None, _) => natural_width(item, fonts),
    }
}

/// How a replaced `<img>` item's measurement width is chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Probe {
    /// Its explicit `width` or intrinsic pixel width, plus the box frame.
    Fixed(f32),
    /// An image with a natural ratio and no natural size (an SVG with only a
    /// `viewBox`) and an auto `width`: it fills the width it is offered
    /// (miaskiewicz/turbo-dom#326); `ratio` is its natural width / height.
    RatioOnly { ratio: f32 },
}

/// The max-content width of a replaced `<img>` flex item: its explicit `width`, else
/// the intrinsic pixel width from the resolver (plus the box frame). `None` for a
/// non-replaced box (the caller falls back to the content measurement). Without this
/// an `<img>` with `width:auto` measured 0 in a flex row â its `max-width:100%` clamps
/// against a 0-width containing block in the scratch measurement â and the item (a
/// logo / hero image) collapsed to nothing.
/// Inline SVG viewports are measured by `frames::measure` before this resource probe.
fn replaced_probe(item: &LayoutBox, images: &ImageCtx, fs: f32) -> Option<Probe> {
    let src = item.image.as_ref().filter(|s| s.replaced)?;
    let bs = item.resolved(ResolveCtx {
        parent_font_size: fs,
        cb_width: 0.0,
    });
    let frame = bs.padding.horizontal() + bs.border.widths().horizontal();
    if let LengthPct::Px(w) = bs.width {
        return Some(Probe::Fixed(block::to_border(w, bs.box_sizing, frame)));
    }
    let (intrinsic, _) = super::imgsize::replaced_intrinsic(images.resolver, src, &item.style)?;
    Some(match intrinsic.natural_ratio {
        Some(ratio) => Probe::RatioOnly { ratio },
        None => Probe::Fixed(intrinsic.width as f32 + frame),
    })
}

/// Whether `item` is a replaced image with a natural ratio and no natural size.
fn is_ratio_only(item: &LayoutBox, images: &ImageCtx) -> bool {
    item.image
        .as_ref()
        .filter(|s| s.replaced && item.svg_viewport.is_none())
        .and_then(|src| super::imgsize::replaced_intrinsic(images.resolver, src, &item.style))
        .is_some_and(|(intrinsic, _)| intrinsic.natural_ratio.is_some())
}

/// The container an item is measured in: its inner (content-box) `width`, and whether
/// it is a row flex container (a column flex or a grid container: `false`).
#[derive(Clone, Copy, Debug)]
struct Fill {
    width: f32,
    row: bool,
    column_height: Option<bool>,
}

/// The border-box width a ratio-only image item takes as a row flex item's base size
/// (miaskiewicz/turbo-dom#326), like Chrome 156: a definite `known_height` (the item
/// stretched in a container of definite height) gives the width through the `ratio`;
/// with no definite or min/max height it is the container's whole inner width less its
/// margins — exactly, where block layout derives the width back from the layout-unit
/// height (400 x 266.65625 against a block's 399.984375); taffy then applies its
/// `min-width` / `max-width`. `None` when a height constraint sizes it instead, which the
/// scratch layout already resolves.
fn ratio_only_row_width(
    item: &LayoutBox,
    (fs, cb_width): (f32, f32),
    known_height: Option<f32>,
    ratio: f32,
) -> Option<f32> {
    let bs = item.resolved(ResolveCtx {
        parent_font_size: fs,
        cb_width,
    });
    if let Some(height) = known_height {
        let frame_v = bs.padding.vertical() + bs.border.widths().vertical();
        let frame_h = bs.padding.horizontal() + bs.border.widths().horizontal();
        return Some((height - frame_v).max(0.0) * ratio + frame_h);
    }
    let free = matches!(bs.height, LengthPct::Auto)
        && matches!(bs.max_height, LengthPct::Auto)
        && matches!(bs.min_height, LengthPct::Auto | LengthPct::Px(..=0.0));
    free.then(|| (cb_width - bs.margin.horizontal()).max(0.0))
}

/// Natural-size replaced items keep their aspect ratio when flex constraints
/// supply a used width. Resolve percentages against the container, not the
/// item's own scratch width, and avoid mixing auto/known sizes in its cache.
fn measure_natural_image(
    item: &LayoutBox,
    images: &ImageCtx,
    known: Size<Option<f32>>,
    (fs, cb_width): (f32, f32),
) -> Option<Size<f32>> {
    let src = item.image.as_ref().filter(|src| src.replaced)?;
    let (intrinsic, _) = super::imgsize::replaced_intrinsic(images.resolver, src, &item.style)?;
    if intrinsic.natural_ratio.is_some() {
        return None;
    }
    let mut bs = item.resolved(ResolveCtx {
        parent_font_size: fs,
        cb_width,
    });
    let frame = (
        bs.padding.horizontal() + bs.border.widths().horizontal(),
        bs.padding.vertical() + bs.border.widths().vertical(),
    );
    let inset = if bs.box_sizing == BoxSizing::BorderBox {
        (0.0, 0.0)
    } else {
        frame
    };
    if let Some(width) = known.width {
        bs.width = LengthPct::Px((width - inset.0).max(0.0));
    }
    if let Some(height) = known.height {
        bs.height = LengthPct::Px((height - inset.1).max(0.0));
    }
    let sizing = super::imgsize::SizeCtx {
        style: &bs,
        cb_width,
        cb_height: None,
        body_height: images.body_height,
    };
    let sized = super::imgsize::size_replaced_live(String::new(), intrinsic, &sizing, 1.0);
    Some(Size {
        width: known.width.unwrap_or(sized.width + frame.0),
        height: known.height.unwrap_or(sized.height + frame.1),
    })
}

fn explicit_content_basis(style: &ComputedStyle) -> bool {
    style
        .get("flex-basis")
        .is_some_and(|value| value.trim() == "content")
        || style
            .get("flex")
            .is_some_and(|value| basis_tokens(value).contains(&"content"))
}

fn content_column_basis(item: &LayoutBox, fs: f32, fill: Fill) -> bool {
    let Some(definite) = fill.column_height else {
        return false;
    };
    let explicit = explicit_content_basis(&item.style);
    let style = item.resolved(ResolveCtx {
        parent_font_size: fs,
        cb_width: fill.width,
    });
    let basis = item_basis(&item.style, style.height, fs);
    explicit
        || (!definite
            && (basis.tag() == taffy::CompactLength::PERCENT_TAG || basis.into_raw().is_calc()))
}

fn specified_content_minimum(style: &BoxStyle, avail: AvailableSpace, content: bool) -> f32 {
    if !content || avail != AvailableSpace::MinContent {
        return f32::INFINITY;
    }
    match style.height {
        LengthPct::Px(height) => block::to_border(
            height,
            style.box_sizing,
            style.padding.vertical() + style.border.widths().vertical(),
        ),
        _ => f32::INFINITY,
    }
}

fn measure_item(
    known: Size<Option<f32>>,
    avail: Size<AvailableSpace>,
    item: &LayoutBox,
    fs: f32,
    fonts: &FontRegistry,
    images: &ImageCtx,
    policy: (
        bool,
        bool,
        Option<f32>,
        Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
        Fill,
        &BoxStyle,
    ),
) -> Size<f32> {
    let (live_geometry, html_font_metrics, html_font_scale, original_units, fill, measured_style) =
        policy;
    let content_basis = content_column_basis(item, fs, fill);
    if fill.row {
        if let Some(size) = measure_natural_image(item, images, known, (fs, fill.width)) {
            return size;
        }
    }
    // A replaced `<img>` sizes from its intrinsic (or explicit) width, a ratio-only one
    // from the width it is offered; other items from a max-content measurement of
    // their content.
    let mut exact_width = None;
    let w = iframe_row_minimum(item, measured_style, (known.width, avail.width, fill.row))
        .unwrap_or_else(|| match replaced_probe(item, images, fs) {
            Some(Probe::Fixed(w)) => w,
            Some(Probe::RatioOnly { ratio }) => {
                // The width it is given, else the space it is offered (a grid area), else
                // the container's (a flex base size is probed under a content constraint).
                let w = known
                    .width
                    .or(avail.width.into_option())
                    .unwrap_or(fill.width);
                if fill.row && known.width.is_none() {
                    exact_width = ratio_only_row_width(item, (fs, fill.width), known.height, ratio);
                }
                w
            }
            None => measure_width(known.width, avail.width, item, fonts, fill.row),
        });
    // Memoize the full sub-layout by proposed width: taffy probes each item several
    // times per solve, and each probe recurses a full layout, so nested flex is
    // exponential without this. `fs` (the flex container's font size) is stable per
    // item. Percentage frames also depend on the current containing-block basis.
    let wants_baseline = native_tree::take_baseline_request();
    // The scratch layout: the item at width `w`, its own containing block at origin.
    let scratch = || {
        {
            let mut bs = measured_style.clone();
            if content_basis {
                bs.height = LengthPct::Auto;
            }
            let mut sd = Diagnostics::default();
            let mut mctx = Ctx {
                auto_min_nodes: std::collections::HashMap::new(),
                fonts,
                // The real resolver, so a replaced `<img>` reaches its intrinsic size in
                // the scratch layout (an empty resolver measured every image to 0).
                images,
                diags: &mut sd,
                // Scratch measurement: the item is its own containing block at origin.
                abs_cb_x: 0.0,
                abs_cb_y: 0.0,
                abs_cb_w: w,
                abs_cb_h: 0.0,
                abs_cb_h_known: false,
                cb_h: 0.0,
                cb_h_known: false,
                quirks_parent: None,
                root_w: w,
                root_h: crate::style::viewport_px().1,
                icb_h: 0.0,
                abs_cb_icb: false,
                fixed_cb: None,
                fixed_heights: None,
                live_geometry,
                planar_static_safe: false,
                planar_live_enabled: false,
                flat_3d_enabled: false,
                will_change_owner_enabled: false,
                no_generated_content: false,

                flex_allocation_witness: None,
                fixed_descendants: std::collections::HashMap::new(),
                used_metrics: None,
                text_capture: None,
                html_font_metrics,
                html_font_scale,
                original_units,
                native_transforms: None,
                floats: Vec::new(),
                table_rows: None,
                dropped_end_margins: std::collections::HashSet::new(),
                sticky_pending: Vec::new(),
                sticky: crate::layout::sticky::StickyState::default(),
                writing: crate::layout::writing::WritingMode::default(),
            };
            block::layout_box_sized_isolated(item, &bs, 0.0, 0.0, w, &mut mctx)
        }
    };
    let probe = || {
        let padding = measured_style.padding;
        let key = [
            w.to_bits(),
            padding.top.to_bits(),
            padding.right.to_bits(),
            padding.bottom.to_bits(),
            padding.left.to_bits(),
            u32::from(content_basis),
        ];
        item.measure_cached(key, || {
            let frag = scratch();
            (frag.width, frag.height)
        })
    };
    // Taffy's grid baseline probe needs the item's first line, which the size caches
    // do not keep: lay it out once more and report that baseline (#537).
    let (cw, ch) = if wants_baseline {
        let frag = scratch();
        native_tree::report_baseline(super::list_marker::first_baseline(std::slice::from_ref(
            &frag,
        )));
        (frag.width, frag.height)
    } else if item.relabel_memo.is_copy() {
        // A relabelled copy's own cache starts empty: share the measurement with the
        // copies made the same way (R2 review #4), keyed by everything the scratch
        // layout reads.
        let mut inputs = super::boxgen::measure_inputs(item, fonts);
        inputs.extend([
            u64::from(w.to_bits()),
            u64::from(fs.to_bits()),
            u64::from(content_basis),
            u64::from(measured_style.padding.top.to_bits()),
            u64::from(measured_style.padding.right.to_bits()),
            u64::from(measured_style.padding.bottom.to_bits()),
            u64::from(measured_style.padding.left.to_bits()),
            std::ptr::from_ref(images.resolver).cast::<()>() as usize as u64,
            u64::from(images.body_height.unwrap_or(-1.0).to_bits()),
            u64::from(live_geometry),
            u64::from(html_font_metrics),
            u64::from(html_font_scale.unwrap_or(0.0).to_bits()),
            original_units.map_or(0, |units| std::ptr::from_ref(units) as usize as u64),
        ]);
        let kind = super::boxgen::MemoKind::FlexMeasure;
        item.relabel_memo.get_or(kind, inputs, probe)
    } else {
        probe()
    };
    Size {
        width: known.width.or(exact_width).unwrap_or(cw),
        height: known.height.unwrap_or(ch.min(specified_content_minimum(
            measured_style,
            avail.height,
            content_basis,
        ))),
    }
}

// --------------------------------------------------------------------------
// solve + placement
// --------------------------------------------------------------------------

fn build_leaves(
    tree: &mut TaffyTree<usize>,
    items: &[LayoutBox],
    (fs, column, width): (f32, bool, f32),
    images: &ImageCtx,
    fonts: &FontRegistry,
    no_generated_content: bool,
    auto_min_nodes: &std::collections::HashMap<crate::NodeId, f32>,
) -> Vec<TaffyId> {
    items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let (bs, edges) = it.resolved_with_edges(ResolveCtx {
                parent_font_size: fs,
                cb_width: 0.0,
            });
            let mut original = item_style(it, &bs, fs, column);
            row_content_basis(&mut original, it, (fs, column, width), fonts, images);
            let mut style = frames::style(original, &bs, edges);
            auto_min_main(&mut style, it, column, no_generated_content);
            if let Some(width) = auto_min_nodes.get(&it.node_id) {
                style.min_size.width = Dimension::length(*width);
            }
            tree.new_leaf_with_context(style, i)
        })
        .collect()
}

fn row_content_basis(
    style: &mut Style,
    item: &LayoutBox,
    (fs, column, width): (f32, bool, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
) {
    if column {
        return;
    }
    let content = explicit_content_basis(&item.style);
    if !content && !style.flex_basis.is_auto() {
        return;
    }
    let bs = item.resolved(ResolveCtx {
        parent_font_size: fs,
        cb_width: width,
    });
    let transferred = match (bs.aspect_ratio, bs.height) {
        (Some(ratio), LengthPct::Px(height)) => Some(height * ratio),
        _ => None,
    };
    if !content && (bs.width != LengthPct::Auto || transferred.is_none()) {
        return;
    }
    let frame = bs.padding.horizontal() + bs.border.widths().horizontal();
    let border = transferred.map_or_else(
        || row_intrinsic_width(item, &bs, fonts, images, width),
        |width| match bs.box_sizing {
            BoxSizing::BorderBox => width,
            BoxSizing::ContentBox => width + frame,
        },
    );
    style.flex_basis = Dimension::length(match bs.box_sizing {
        BoxSizing::BorderBox => border,
        BoxSizing::ContentBox => (border - frame).max(0.0),
    });
}

fn row_intrinsic_width(
    item: &LayoutBox,
    bs: &BoxStyle,
    fonts: &FontRegistry,
    images: &ImageCtx,
    width: f32,
) -> f32 {
    if let Some(viewport) = &item.svg_viewport {
        let mut style = bs.clone();
        style.width = LengthPct::Auto;
        let (width, _) = viewport.size(&super::imgsize::SizeCtx {
            style: &style,
            cb_width: width,
            cb_height: None,
            body_height: images.body_height,
        });
        return width + bs.padding.horizontal() + bs.border.widths().horizontal();
    }
    let intrinsic = item
        .image
        .as_ref()
        .filter(|src| src.replaced)
        .and_then(|src| super::imgsize::replaced_intrinsic(images.resolver, src, &item.style));
    let Some((intrinsic, _)) = intrinsic else {
        return intrinsic_natural_width(item, bs, fonts);
    };
    let mut style = bs.clone();
    style.width = LengthPct::Auto;
    let sized = super::imgsize::size_replaced_live(
        String::new(),
        intrinsic,
        &super::imgsize::SizeCtx {
            style: &style,
            cb_width: 0.0,
            cb_height: None,
            body_height: images.body_height,
        },
        1.0,
    );
    sized.width + bs.padding.horizontal() + bs.border.widths().horizontal()
}

/// Scrollable overflow uses a zero automatic minimum; visible/clip retain content.
fn scrollable_overflow(style: &ComputedStyle) -> bool {
    let mut parts = style
        .get("overflow")
        .unwrap_or("visible")
        .split_whitespace();
    let x = parts.next().unwrap_or("visible");
    let y = parts.next().unwrap_or(x);
    [("overflow-x", x), ("overflow-y", y)]
        .into_iter()
        .any(|(axis, fallback)| {
            matches!(
                style.get(axis).unwrap_or(fallback).trim(),
                "hidden" | "scroll" | "auto"
            )
        })
}

fn auto_min_main(style: &mut Style, item: &LayoutBox, column: bool, no_generated_content: bool) {
    let prop = if column { "min-height" } else { "min-width" };
    let auto = item.style.get(prop).is_none_or(|v| v.trim() == "auto");
    if auto && !scrollable_overflow(&item.style) {
        if column {
            if empty_column_auto_min(item, no_generated_content) {
                style.min_size.height = Dimension::length(0.0);
            } else {
                style.min_size.height = Dimension::auto();
            }
        } else if has_only_out_of_flow_content(item)
            || (no_generated_content && is_empty_flow_content(item))
        {
            style.min_size.width = Dimension::length(0.0);
        } else {
            style.min_size.width = Dimension::auto();
        }
    }
}

fn empty_column_auto_min(item: &LayoutBox, no_generated_content: bool) -> bool {
    no_generated_content
        && (is_empty_flow_content(item)
            || (has_fixed_out_of_flow_child(item)
                && crate::layout_snapshot::fixed_containing::establishes_transform(&item.style)
                && has_only_out_of_flow_content(item)))
}

fn is_empty_flow_content(item: &LayoutBox) -> bool {
    if item.is_replaced() || item.style.get("aspect-ratio").is_some() {
        return false;
    }
    match &item.kind {
        BoxKind::Block(kids) => kids.is_empty(),
        BoxKind::Lines(items) => items.is_empty(),
        _ => false,
    }
}

// Empty columns derive their automatic main size from definite flex bases.
// This internal solver size does not change CSS percentage definiteness in Ctx.
fn empty_column_main_size(items: &[LayoutBox], root: &Style, fs: f32, cw: f32) -> Option<f32> {
    let mut height = 0.0_f64;
    let mut count = 0usize;
    for item in items {
        if item.out_of_flow() {
            continue;
        }
        empty_column_content(item)?;
        let basis = empty_column_basis(item, fs, cw)?;
        height += f64::from(basis.value());
        count += 1;
    }
    if root.gap.height.into_raw().tag() != taffy::CompactLength::LENGTH_TAG {
        return None;
    }
    height += f64::from(root.gap.height.into_raw().value()) * count.saturating_sub(1) as f64;
    let height = (height as f32)
        .min(empty_column_bound(root.max_size.height, f32::INFINITY)?)
        .max(empty_column_bound(root.min_size.height, 0.0)?);
    (height.is_finite() && (0.0..=1_000_000.0).contains(&height)).then_some(height)
}

fn empty_column_content(item: &LayoutBox) -> Option<()> {
    (is_empty_flow_content(item) || has_only_out_of_flow_content(item)).then_some(())
}

fn empty_column_bound(value: Dimension, auto: f32) -> Option<f32> {
    if value.is_auto() {
        Some(auto)
    } else if value.tag() == taffy::CompactLength::LENGTH_TAG {
        Some(value.value())
    } else {
        None
    }
}

fn empty_column_basis(item: &LayoutBox, fs: f32, cw: f32) -> Option<Dimension> {
    let bs = item.resolved(ResolveCtx {
        parent_font_size: fs,
        cb_width: cw,
    });
    let border = bs.border.widths();
    if item.is_replaced()
        || bs.aspect_ratio.is_some()
        || !matches!(bs.min_height, LengthPct::Auto | LengthPct::Px(0.0))
        || bs.max_height != LengthPct::Auto
        || [
            bs.margin.top,
            bs.margin.right,
            bs.margin.bottom,
            bs.margin.left,
            bs.padding.top,
            bs.padding.right,
            bs.padding.bottom,
            bs.padding.left,
            border.top,
            border.right,
            border.bottom,
            border.left,
        ]
        .into_iter()
        .any(|edge| edge != 0.0)
    {
        return None;
    }
    let basis = item_basis(&item.style, bs.height, fs);
    if basis.tag() != taffy::CompactLength::LENGTH_TAG
        || !basis.value().is_finite()
        || basis.value() < 0.0
    {
        return None;
    }
    Some(basis)
}

fn has_fixed_out_of_flow_child(item: &LayoutBox) -> bool {
    let fixed = |child: &LayoutBox| {
        child.style.get("-internal-top-layer").is_none()
            && child
                .style
                .get("position")
                .is_some_and(|p| p.trim().eq_ignore_ascii_case("fixed"))
    };
    match &item.kind {
        BoxKind::Block(kids) => kids.iter().any(fixed),
        BoxKind::Lines(items) => items
            .iter()
            .any(|it| matches!(it, InlineItem::Atomic(child) if fixed(child))),
        _ => false,
    }
}

fn has_only_out_of_flow_content(item: &LayoutBox) -> bool {
    if item.is_replaced() || item.style.get("aspect-ratio").is_some() {
        return false;
    }
    match &item.kind {
        BoxKind::Block(kids) => !kids.is_empty() && kids.iter().all(LayoutBox::out_of_flow),
        BoxKind::Lines(items) => {
            let mut found = false;
            let only = items.iter().all(|item| match item {
                InlineItem::Atomic(child) if child.out_of_flow() => {
                    found = true;
                    true
                }
                InlineItem::SourceBreak { .. } => true,
                _ => false,
            });
            only && found
        }
        BoxKind::Flex(_) | BoxKind::Grid(_) | BoxKind::Table(_) | BoxKind::Marker(_) => false,
    }
}

fn solve(
    tree: &mut TaffyTree<usize>,
    root: TaffyId,
    items: &[LayoutBox],
    (fs, cw): (f32, f32),
    fill: Fill,
    ctx: &Ctx,
) {
    // Browser CSS geometry preserves fractional advances; whole-pixel rounding
    // belongs only to the legacy PDF layout policy.
    if ctx.html_font_metrics || ctx.live_geometry || super::geometry_policy::fractional() {
        tree.disable_rounding();
    }
    let avail = Size {
        width: AvailableSpace::Definite(cw),
        height: AvailableSpace::MaxContent,
    };
    tree.compute_layout_with_measure(root, avail, |known, av, _node, ctx_idx, style, parent| {
        let idx = *ctx_idx.expect("leaf context");
        frames::measure(known, av, parent, style, (&items[idx], fs), ctx, fill)
    });
}

/// Lay out one placed item; `axis`: `Some(column)` for a flex item, `None` for a grid
/// item.
fn place_one(
    item: &LayoutBox,
    layout: &Layout,
    parent_width: f32,
    (cx, cy, fs): (f32, f32, f32),
    axis: Option<(bool, AlignItems, bool)>,
    ctx: &mut Ctx,
) -> Fragment {
    let column = axis.is_some_and(|(column, _, _)| column);
    let stretch = axis.is_none_or(|(_, parent, _)| {
        align_self(&item.style).unwrap_or(parent) == AlignItems::Stretch
    });
    let mut bs = item.resolved(ResolveCtx {
        parent_font_size: fs,
        cb_width: parent_width,
    });
    bs.padding = frames::edges(layout.padding);
    let mut height_basis = block::ContentHeightBasis::Declared;
    // taffy has resolved this item's main-axis size (column `flex-basis`/`grow`)
    // and cross-axis size (row `align-items:stretch`). Force that border-box height
    // onto the item's own layout as a definite content-box height, so it drives the
    // fragment height AND is exposed to the item's own content (nested flex,
    // `%` heights) — otherwise the item collapses back to its content height and a
    // `flex:1` / stretched item, and anything it centres, is placed wrong. An item
    // whose height taffy left at auto keeps its content height (basis == content). In a
    // column the height is the main size, so taffy's always wins over a `px` `height`
    // (a `flex-basis`, grow or shrink; miaskiewicz/turbo-dom#86).
    // Absolute percentages already used the finalized padding-box height in
    // Taffy, even when the flex container's own CSS height remains indefinite.
    if item.out_of_flow() || column || stretch || matches!(bs.height, LengthPct::Px(_)) {
        let inset_v = bs.padding.vertical() + bs.border.widths().vertical();
        bs.height = LengthPct::Px((layout.size.height - inset_v).max(0.0));
        height_basis = item_height_basis(
            axis,
            item,
            bs.font_size,
            (layout.size.height - inset_v).max(0.0),
        );
        if bs.box_sizing == BoxSizing::BorderBox {
            // The item's own border-box `min-height` / `max-height` become content-box
            // lengths with it, so they don't add the frame twice (0.7.0 review R3 #2).
            bs.min_height = content_height(bs.min_height, inset_v);
            bs.max_height = content_height(bs.max_height, inset_v);
        }
        bs.box_sizing = BoxSizing::ContentBox;
    }
    // An auto-width ratio-only grid image derives its width back from the
    // quantized height; flex items instead retain their allocated width.
    let ratio_grid =
        axis.is_none() && bs.width == LengthPct::Auto && is_ratio_only(item, ctx.images);
    if !ratio_grid {
        used_width(&mut bs, layout.size.width);
    }
    let width = layout
        .size
        .width
        .max(bs.padding.horizontal() + bs.border.widths().horizontal());
    // The context's positioned containing-block frame is already global. Lay
    // the item there too: translating a local subtree afterward would also move
    // absolute descendants belonging to an outer containing block a second time.
    let mut frag = block::layout_box_sized_isolated_with_height_basis(
        item,
        &bs,
        (cx + layout.location.x, cy + layout.location.y),
        width,
        height_basis,
        ctx,
    );
    item_stacking_context(&mut frag, bs.z_index);
    frag
}

// A non-positioned flex/grid item with a non-auto z-index establishes a
// context too. Its in-flow identity remains unchanged for layout/baselines.
fn item_stacking_context(fragment: &mut Fragment, z_index: Option<i32>) {
    if z_index.is_some() {
        fragment.z_index = z_index;
        fragment.establishes_stacking_context = true;
    }
}

fn item_height_basis(
    axis: Option<(bool, AlignItems, bool)>,
    item: &LayoutBox,
    fs: f32,
    height: f32,
) -> block::ContentHeightBasis {
    match axis {
        Some((true, _, false)) if !definite_item_basis(item, fs) => {
            block::ContentHeightBasis::Indefinite
        }
        _ => block::ContentHeightBasis::Definite(height),
    }
}

fn definite_item_basis(item: &LayoutBox, fs: f32) -> bool {
    let bs = item.resolved(ResolveCtx {
        parent_font_size: fs,
        cb_width: 0.0,
    });
    bs.aspect_ratio.is_some()
        || item_basis(&item.style, bs.height, fs).tag() == taffy::CompactLength::LENGTH_TAG
}

fn used_width(bs: &mut BoxStyle, width: f32) {
    // The solver already applied preferred and min/max widths against the
    // containing block. Reapplying percentages against the allocated item width
    // would constrain it a second time and give its descendants the wrong width.
    let frame = bs.padding.horizontal() + bs.border.widths().horizontal();
    bs.width = match bs.box_sizing {
        BoxSizing::BorderBox => LengthPct::Px(width),
        BoxSizing::ContentBox => LengthPct::Px((width - frame).max(0.0)),
    };
    bs.min_width = LengthPct::Auto;
    bs.max_width = LengthPct::Auto;
}

/// A border-box `px` length as a content-box one (`inset`: padding and border on that
/// axis); percentages and `auto` / `none` are left as they are.
fn content_height(lp: LengthPct, inset: f32) -> LengthPct {
    match lp {
        LengthPct::Px(v) => LengthPct::Px((v - inset).max(0.0)),
        other => other,
    }
}

fn place_items(
    tree: &TaffyTree<usize>,
    leaves: &[TaffyId],
    items: &[LayoutBox],
    origin: (f32, f32, f32),
    axis: Option<(bool, AlignItems, bool)>,
    ctx: &mut Ctx,
) -> Vec<Fragment> {
    let mut frags = Vec::new();
    for (i, leaf) in leaves.iter().enumerate() {
        let layout = tree.layout(*leaf).expect("item layout");
        frags.push(place_one(
            &items[i],
            layout,
            tree.parent_size(*leaf).width.unwrap_or(0.0),
            origin,
            axis,
            ctx,
        ));
    }
    frags
}

// --------------------------------------------------------------------------
// grid (taffy owns the grid algorithm; we map CSS templates + gaps)
// --------------------------------------------------------------------------

/// One explicit-gap axis: `column-gap`/`row-gap`, falling back to `gap`.
fn gap_axis(s: &ComputedStyle, axis: &str) -> LengthPercentage {
    let px = match s.get(axis) {
        Some(v) => parse_px(v, DEFAULT_FONT_SIZE),
        None => gap_shorthand(s, axis == "column-gap"),
    }
    .unwrap_or(0.0);
    LengthPercentage::length(px)
}

/// Parse a `minmax(min, max)` track, if `t` is one (both sides required).
fn minmax_track(t: &str) -> Option<NonRepeatedTrackSizingFunction> {
    let inner = t
        .strip_prefix("minmax(")
        .and_then(|x| x.strip_suffix(')'))?;
    let (a, b) = inner.split_once(',')?;
    Some(minmax(min_track(a), max_track(b)))
}

/// One grid track: `1fr`, `50%`, `200px`/`15.5rem`, `minmax(min, max)`, or
/// `auto`/`min-content`/`max-content` (â taffy `AUTO`). Unparsable â `AUTO`.
fn track_of(tok: &str) -> TrackSizingFunction {
    single_track(tok).into()
}

/// [`track_of`] as the non-repeated track an auto-`repeat()` lists.
fn single_track(tok: &str) -> NonRepeatedTrackSizingFunction {
    let t = tok.trim();
    if let Some(mm) = minmax_track(t) {
        return mm;
    }
    if let Some(kw) = keyword_track(t) {
        return kw;
    }
    scalar_track(t).unwrap_or(NonRepeatedTrackSizingFunction::AUTO)
}

/// `min-content`/`max-content` size the track to the items' content (a
/// `grid-template-rows:min-content` row hugs its tallest cell's min-content height);
/// mapping them to `AUTO` would let the row stretch to the container instead. Any
/// other token is not a keyword track (`None`).
fn keyword_track(t: &str) -> Option<NonRepeatedTrackSizingFunction> {
    match t {
        "min-content" => Some(minmax(
            MinTrackSizingFunction::MIN_CONTENT,
            MaxTrackSizingFunction::MIN_CONTENT,
        )),
        "max-content" => Some(minmax(
            MinTrackSizingFunction::MAX_CONTENT,
            MaxTrackSizingFunction::MAX_CONTENT,
        )),
        _ => None,
    }
}

/// A single scalar track: `1fr`, `50%`, or a length (`200px`/`15.5rem`). `None` if
/// the token matches none of those (the caller falls back to `AUTO`).
fn scalar_track(t: &str) -> Option<NonRepeatedTrackSizingFunction> {
    if let Some(f) = t
        .strip_suffix("fr")
        .and_then(|x| x.trim().parse::<f32>().ok())
    {
        return Some(fr(f));
    }
    if let Some(p) = t
        .strip_suffix('%')
        .and_then(|x| x.trim().parse::<f32>().ok())
    {
        return Some(percent(p / 100.0));
    }
    parse_px(t, DEFAULT_FONT_SIZE).map(NonRepeatedTrackSizingFunction::from_length)
}

/// The min side of a `minmax()` (no `fr` allowed): length/`%`, else `auto`.
fn min_track(t: &str) -> MinTrackSizingFunction {
    let t = t.trim();
    if let Some(p) = t
        .strip_suffix('%')
        .and_then(|x| x.trim().parse::<f32>().ok())
    {
        return MinTrackSizingFunction::from_percent(p / 100.0);
    }
    if !t.ends_with("fr") {
        if let Some(px) = parse_px(t, DEFAULT_FONT_SIZE) {
            return MinTrackSizingFunction::from_length(px);
        }
    }
    MinTrackSizingFunction::AUTO
}

/// The max side of a `minmax()`: `fr`/length/`%`, else `auto`.
fn max_track(t: &str) -> MaxTrackSizingFunction {
    let t = t.trim();
    if let Some(f) = t
        .strip_suffix("fr")
        .and_then(|x| x.trim().parse::<f32>().ok())
    {
        return fr(f);
    }
    if let Some(p) = t
        .strip_suffix('%')
        .and_then(|x| x.trim().parse::<f32>().ok())
    {
        return MaxTrackSizingFunction::from_percent(p / 100.0);
    }
    if let Some(px) = parse_px(t, DEFAULT_FONT_SIZE) {
        return MaxTrackSizingFunction::from_length(px);
    }
    MaxTrackSizingFunction::AUTO
}

/// A `grid-template-areas` map: area name â the grid-line rectangle it covers
/// `(row_start, row_end, col_start, col_end)`, 0-based cell indices (converted to
/// 1-based taffy lines at use).
type AreaMap = HashMap<String, (i16, i16, i16, i16)>;

/// Parse `grid-template-areas: "a b" "a c"` (each quoted string is a row of
/// space-separated cell names; `.` is an empty cell) into an [`AreaMap`].
fn grid_areas(value: &str) -> AreaMap {
    let mut map: AreaMap = HashMap::new();
    for (r, row) in quoted_rows(value)
        .into_iter()
        .take(grid_capacity::MAX_TRACKS)
        .enumerate()
    {
        for (c, name) in row
            .split_whitespace()
            .take(grid_capacity::MAX_TRACKS)
            .enumerate()
        {
            if name == "." {
                continue;
            }
            let (r, c) = (r as i16, c as i16);
            let cell = map.entry(name.to_string()).or_insert((r, r, c, c));
            cell.0 = cell.0.min(r);
            cell.1 = cell.1.max(r);
            cell.2 = cell.2.min(c);
            cell.3 = cell.3.max(c);
        }
    }
    map
}

/// The quoted row strings of a `grid-template-areas` value (`'â¦'` or `"â¦"`).
fn quoted_rows(value: &str) -> Vec<String> {
    let mut rows = Vec::new();
    let mut rest = value;
    while let Some(open) = rest.find(['"', '\'']) {
        let quote = rest.as_bytes()[open] as char;
        rest = &rest[open + 1..];
        match rest.find(quote) {
            Some(close) => {
                rows.push(rest[..close].to_string());
                rest = &rest[close + 1..];
            }
            None => break,
        }
    }
    rows
}

/// Column count implied by a `grid-template-areas` map (max column line used).
fn area_cols(areas: &AreaMap) -> usize {
    areas
        .values()
        .map(|&(_, _, _, c1)| c1 as usize + 1)
        .max()
        .unwrap_or(0)
}

/// Row count implied by a `grid-template-areas` map (max row line used).
fn area_rows(areas: &AreaMap) -> usize {
    areas
        .values()
        .map(|&(_, r1, _, _)| r1 as usize + 1)
        .max()
        .unwrap_or(0)
}

/// Keep explicit `tracks` if present; otherwise synthesize `n` AUTO tracks so a
/// grid declared only via `grid-template-areas` still has tracks to place into.
fn fill_tracks(tracks: Vec<TrackSizingFunction>, n: usize) -> Vec<TrackSizingFunction> {
    if tracks.is_empty() {
        vec![TrackSizingFunction::AUTO; n.min(grid_capacity::MAX_TRACKS)]
    } else {
        tracks
    }
}

/// A grid item's row/column line spans from `grid-area: <name>` resolved against
/// the container's `grid-template-areas`. `None` when the item names no area (taffy
/// then auto-places it). Grid lines are 1-based with an exclusive end line.
fn area_placement(
    item: &LayoutBox,
    areas: &AreaMap,
) -> Option<(Line<GridPlacement>, Line<GridPlacement>)> {
    let name = item.style.get("grid-area")?.trim();
    let &(r0, r1, c0, c1) = areas.get(name)?;
    let row = Line {
        start: line(r0 + 1),
        end: line(r1 + 2),
    };
    let col = Line {
        start: line(c0 + 1),
        end: line(c1 + 2),
    };
    Some((row, col))
}

/// `repeat(N, <tracks>)` expanded into N copies of its track list; `repeat(auto-fill
/// | auto-fit, <tracks>)` kept as taffy's auto-repetition, which fills the container
/// with as many tracks as fit (`auto-fit` then collapses the empty ones;
/// miaskiewicz/turbo-dom#201).
fn parse_repeat(tok: &str) -> Option<Vec<TrackSizingFunction>> {
    let inner = tok.trim().strip_prefix("repeat(")?.strip_suffix(')')?;
    let (count, tracks) = inner.split_once(',')?;
    let tokens = super::value::css_value_tokens(tracks);
    let auto = match count.trim() {
        "auto-fill" => GridTrackRepetition::AutoFill,
        "auto-fit" => GridTrackRepetition::AutoFit,
        n => {
            let count = grid_capacity::decimal(n, grid_capacity::MAX_TRACKS)?;
            let one: Vec<TrackSizingFunction> = tokens
                .into_iter()
                .take(grid_capacity::MAX_TRACKS)
                .map(track_of)
                .collect();
            return Some(
                one.iter()
                    .cloned()
                    .cycle()
                    .take(
                        count
                            .saturating_mul(one.len())
                            .min(grid_capacity::MAX_TRACKS),
                    )
                    .collect(),
            );
        }
    };
    let singles = tokens
        .into_iter()
        .take(grid_capacity::MAX_TRACKS)
        .map(single_track)
        .collect();
    Some(vec![TrackSizingFunction::Repeat(auto, singles)])
}

/// Parse a `grid-template-columns`/`-rows` value into taffy tracks. Empty /
/// `none` â no explicit tracks (taffy's implicit-grid auto-placement applies).
fn grid_tracks(spec: Option<&str>) -> Vec<TrackSizingFunction> {
    let Some(spec) = spec
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "none")
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for tok in super::value::css_value_tokens(spec) {
        if out.len() == grid_capacity::MAX_TRACKS {
            break;
        }
        match parse_repeat(tok) {
            Some(rep) => out.extend(rep.into_iter().take(grid_capacity::MAX_TRACKS - out.len())),
            None => out.push(track_of(tok)),
        }
    }
    out
}

/// Implicit tracks repeat their authored size list.
fn grid_auto_tracks(style: &ComputedStyle, name: &str) -> Vec<NonRepeatedTrackSizingFunction> {
    let Some(spec) = style.get(name) else {
        return Vec::new();
    };
    super::value::css_value_tokens(spec)
        .into_iter()
        .take(grid_capacity::MAX_TRACKS)
        .map(single_track)
        .collect()
}

/// The track list for one axis: the longhand `grid-template-columns`/`-rows`, or,
/// if absent, the corresponding side of the `grid-template` / `grid` shorthand
/// (`<rows> / <cols>`). Parsing the shorthand matters for real pages (e.g.
/// Wikipedia's Vector `grid-template: â¦ / 12.25rem minmax(0,1fr)`): without it the
/// axis falls back to AUTO tracks, which with named areas makes taffy content-size
/// a huge subtree per track â pathologically slow â instead of using fixed tracks.
fn axis_tracks(s: &ComputedStyle, longhand: &str, want_cols: bool) -> Vec<TrackSizingFunction> {
    let explicit = grid_tracks(s.get(longhand));
    if !explicit.is_empty() {
        return explicit;
    }
    grid_tracks(shorthand_axis(s, want_cols).as_deref())
}

/// The rows (`before /`) or columns (`after /`) side of a `grid-template` / `grid`
/// shorthand, with any quoted `grid-template-areas` row strings stripped out.
fn shorthand_axis(s: &ComputedStyle, want_cols: bool) -> Option<String> {
    let value = s.get("grid-template").or_else(|| s.get("grid"))?;
    let (rows, cols) = value.split_once('/')?;
    let part = strip_quoted(if want_cols { cols } else { rows });
    let part = part.trim();
    (!part.is_empty()).then(|| part.to_string())
}

/// Advance `chars` past the next occurrence of `quote` (its closing delimiter).
fn skip_quoted(chars: &mut impl Iterator<Item = char>, quote: char) {
    for c in chars {
        if c == quote {
            break;
        }
    }
}

/// Remove single/double-quoted segments (area-template rows) from a value.
fn strip_quoted(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '"' || ch == '\'' {
            skip_quoted(&mut chars, ch);
        } else {
            out.push(ch);
        }
    }
    out
}

fn content_alignment(style: &ComputedStyle) -> Option<JustifyContent> {
    let value = style.get("align-content")?.trim();
    [
        ("stretch", JustifyContent::Stretch),
        ("start", JustifyContent::FlexStart),
        ("flex-start", JustifyContent::FlexStart),
        ("end", JustifyContent::FlexEnd),
        ("flex-end", JustifyContent::FlexEnd),
        ("center", JustifyContent::Center),
        ("space-between", JustifyContent::SpaceBetween),
        ("space-around", JustifyContent::SpaceAround),
        ("space-evenly", JustifyContent::SpaceEvenly),
    ]
    .into_iter()
    .find_map(|(name, alignment)| value.eq_ignore_ascii_case(name).then_some(alignment))
}

fn grid_flow_token(token: &str) -> Option<u8> {
    [("row", 1_u8), ("column", 2), ("dense", 4)]
        .into_iter()
        .find_map(|(name, flag)| token.eq_ignore_ascii_case(name).then_some(flag))
}

fn grid_auto_flow(style: &ComputedStyle) -> taffy::GridAutoFlow {
    let mut flags = 0;
    for token in style
        .get("grid-auto-flow")
        .unwrap_or("row")
        .split_whitespace()
    {
        let Some(flag) = grid_flow_token(token) else {
            return taffy::GridAutoFlow::Row;
        };
        if flags & flag != 0 {
            return taffy::GridAutoFlow::Row;
        }
        flags |= flag;
    }
    match flags {
        2 => taffy::GridAutoFlow::Column,
        4 | 5 => taffy::GridAutoFlow::RowDense,
        6 => taffy::GridAutoFlow::ColumnDense,
        _ => taffy::GridAutoFlow::Row,
    }
}

fn grid_container_style(
    container: &LayoutBox,
    cw: f32,
    areas: &AreaMap,
    fs: f32,
    known_height: Option<f32>,
) -> Style {
    let s = &container.style;
    // Both formatting contexts share the block-owned content-height boundary.
    let dimensions = container_style(container, cw, fs, known_height);
    // Explicit tracks (longhand or the `grid-template` shorthand), else â when only
    // `grid-template-areas` is given â one AUTO track per area column/row so named
    // placement still has a grid to land in.
    let cols = axis_tracks(s, "grid-template-columns", true);
    let rows = axis_tracks(s, "grid-template-rows", false);
    let cols = fill_tracks(cols, area_cols(areas));
    let rows = fill_tracks(rows, area_rows(areas));
    Style {
        display: Display::Grid,
        grid_template_columns: cols.into_iter().collect(),
        grid_template_rows: rows.into_iter().collect(),
        grid_auto_flow: grid_auto_flow(s),
        grid_auto_rows: grid_auto_tracks(s, "grid-auto-rows").into_iter().collect(),
        grid_auto_columns: grid_auto_tracks(s, "grid-auto-columns")
            .into_iter()
            .collect(),
        gap: Size {
            width: gap_axis(s, "column-gap"),
            height: gap_axis(s, "row-gap"),
        },
        justify_content: justify_content_grid(s),
        align_content: content_alignment(s),
        justify_items: justify_items(s),
        align_items: align_items(s),
        size: dimensions.size,
        min_size: dimensions.min_size,
        max_size: dimensions.max_size,
        ..Default::default()
    }
}

/// Grid leaves, each carrying its `grid-area` line placement (against `areas`)
/// on top of the shared item style; unnamed items keep taffy auto-placement.
fn build_grid_leaves(
    tree: &mut TaffyTree<usize>,
    items: &[LayoutBox],
    fs: f32,
    areas: &AreaMap,
    container: &ComputedStyle,
) -> Vec<TaffyId> {
    items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let (bs, edges) = it.resolved_with_edges(ResolveCtx {
                parent_font_size: fs,
                cb_width: 0.0,
            });
            let mut style = item_style(it, &bs, fs, false);
            // Grid has no flex-basis: an explicit width must reach its own size
            // constraint instead of becoming the track's stretch width — under every
            // layout policy (the HTML path too, miaskiewicz/turbo-dom#267).
            style.size = item_size(&bs);
            // Taffy owns the typed frame and the content-/border-box conversion.
            let mut style = frames::style(style, &bs, edges);
            if it
                .style
                .get("min-width")
                .is_none_or(|value| value.trim() == "auto")
            {
                style.min_size.width = Dimension::auto();
            }
            // taffy's track sizing reads the preferred size unclamped: a `px` size
            // reaches it already within its `px` min / max, like Chrome's used size.
            style.size = Size {
                width: clamp_len(style.size.width, style.min_size.width, style.max_size.width),
                height: clamp_len(
                    style.size.height,
                    style.min_size.height,
                    style.max_size.height,
                ),
            };
            // Grid items carry their own `justify-self` (flex has none). Its default
            // is `stretch` via the container's `justify-items`; a `center`/`start`/
            // `end` value here instead sizes the item to its own width and aligns it
            // in the track.
            style.justify_self = justify_self(&it.style);
            frames::grid_alignment(&mut style, it, container);
            if let Some((row, col)) = area_placement(it, areas) {
                style.grid_row = row;
                style.grid_column = col;
            } else {
                // Explicit line placement (`grid-column`/`grid-row`) when the grid uses
                // no named areas — `span N` in particular: nike's header items are
                // `grid-column:span 6` in a 12-col grid, so each should fill half the
                // bar; unparsed, taffy auto-placed them one column wide and the utility
                // nav collapsed to ~99px.
                if let Some(col) = grid_line(it.style.get("grid-column")) {
                    style.grid_column = col;
                }
                if let Some(row) = grid_line(it.style.get("grid-row")) {
                    style.grid_row = row;
                }
            }
            tree.new_leaf_with_context(style, i)
        })
        .collect()
}

/// A `px` taffy length clamped by `px` `min` / `max` lengths (`min` wins, as in CSS);
/// any other length or bound is left to taffy.
fn clamp_len(d: Dimension, min: Dimension, max: Dimension) -> Dimension {
    let px = |d: Dimension| (d.tag() == taffy::CompactLength::LENGTH_TAG).then(|| d.value());
    let Some(mut v) = px(d) else {
        return d;
    };
    if let Some(hi) = px(max) {
        v = v.min(hi);
    }
    if let Some(lo) = px(min) {
        v = v.max(lo);
    }
    Dimension::length(v)
}

/// A CSS `grid-column`/`grid-row` value → taffy line placement. Handles `span N`,
/// a single line index, and the `start / end` two-value form. `None` for `auto` or
/// an unparseable value (taffy keeps its auto-placement default).
fn grid_line(value: Option<&str>) -> Option<Line<GridPlacement>> {
    let v = value?.trim();
    if v.is_empty() || v.eq_ignore_ascii_case("auto") {
        return None;
    }
    let (start, end) = v
        .split_once('/')
        .map_or((v, ""), |(a, b)| (a.trim(), b.trim()));
    Some(Line {
        start: grid_placement(start),
        end: grid_placement(end),
    })
}

fn grid_placement(tok: &str) -> GridPlacement {
    if let Some(n) = tok
        .strip_prefix("span")
        .and_then(|r| grid_capacity::decimal(r.trim(), grid_capacity::MAX_TRACKS))
    {
        return if n == 0 {
            GridPlacement::Auto
        } else {
            span(n as u16)
        };
    }
    let (negative, digits) = tok
        .strip_prefix('-')
        .map_or((false, tok), |digits| (true, digits));
    grid_capacity::decimal(digits, grid_capacity::MAX_TRACKS * 2 + 1)
        .map_or(GridPlacement::Auto, |n| {
            line(if negative { -(n as i16) } else { n as i16 })
        })
}

/// Lay out a grid container's items into the content box at `(cx, cy)` of width
/// `cw`. Items are placed by `grid-area` (against the container's
/// `grid-template-areas`) or auto-placed into the tracks. Returns galley-absolute
/// fragments and the content height.
pub(crate) fn layout_grid(
    container: &LayoutBox,
    items: &[LayoutBox],
    cx: f32,
    cy: f32,
    cw: f32,
    bs: &BoxStyle,
    ctx: &mut Ctx,
) -> (Vec<Fragment>, f32) {
    if items.is_empty() {
        return (Vec::new(), 0.0);
    }
    let fs = bs.font_size;
    let areas = container
        .style
        .get("grid-template-areas")
        .map(grid_areas)
        .unwrap_or_default();
    let _calc_scope = native_tree::CalcScope::new(ctx.html_font_scale);
    let mut tree: TaffyTree<usize> = TaffyTree::new();
    let leaves = build_grid_leaves(&mut tree, items, fs, &areas, &container.style);
    let root = tree.new_with_children(
        frames::container(
            grid_container_style(
                container,
                cw,
                &areas,
                fs,
                ctx.cb_h_known.then_some(ctx.cb_h),
            ),
            bs,
        ),
        &leaves,
    );
    let fill = Fill {
        width: cw,
        row: false,
        column_height: None,
    };
    grid_tracks::solve_grid(&mut tree, root, &leaves, items, (fs, cw), fill, ctx);
    let border = bs.border.widths();
    let origin = (
        cx - bs.padding.left - border.left,
        cy - bs.padding.top - border.top,
        fs,
    );
    let frags = place_items(&tree, &leaves, items, origin, None, ctx);
    let height = (tree.layout(root).expect("root layout").size.height
        - bs.padding.vertical()
        - border.vertical())
    .max(0.0);
    (frags, height)
}

/// Lay out a flex container's items into the content box at `(cx, cy)` of width
/// `cw`. Returns the item fragments (galley-absolute) and the content height.
pub(crate) fn layout_flex(
    container: &LayoutBox,
    items: &[LayoutBox],
    cx: f32,
    cy: f32,
    cw: f32,
    bs: &BoxStyle,
    ctx: &mut Ctx,
) -> (Vec<Fragment>, f32) {
    if items.is_empty() {
        return (Vec::new(), 0.0);
    }
    // CSS `order` reorders a flex container's visual items (CSS Flexbox 1 §5.4);
    // taffy 0.8 lays items out in storage order. Materialize a stable sort by
    // `order` here so the taffy tree, the solver and `place` all see the items
    // in their visual order; out-of-flow items keep their source position.
    let reordered = reorder_flex_items_by_css_order(items);
    let items = reordered.as_deref().unwrap_or(items);
    let fs = bs.font_size;
    let _calc_scope = native_tree::CalcScope::new(ctx.html_font_scale);
    let mut tree: TaffyTree<usize> = TaffyTree::new();
    let column = matches!(
        flex_direction(&container.style),
        FlexDirection::Column | FlexDirection::ColumnReverse
    );
    let leaves = build_leaves(
        &mut tree,
        items,
        (fs, column, cw),
        ctx.images,
        ctx.fonts,
        ctx.no_generated_content,
        &ctx.auto_min_nodes,
    );
    let mut root_style = container_style(container, cw, fs, ctx.cb_h_known.then_some(ctx.cb_h));
    if column && ctx.no_generated_content && root_style.size.height.is_auto() {
        if let Some(height) = empty_column_main_size(items, &root_style, fs, cw) {
            root_style.size.height = Dimension::length(height);
        }
    }
    let root = tree.new_with_children(root_style, &leaves);

    tree.enable_native_css_units(root, container, items, ctx);
    if column && !ctx.cb_h_known {
        tree.resolve_indefinite_column_percentages(root);
    }
    let fill = Fill {
        width: cw,
        row: !column,
        column_height: column.then_some(ctx.cb_h_known),
    };
    solve(&mut tree, root, items, (fs, cw), fill, ctx);
    let height = tree.layout(root).expect("root layout").size.height;
    let frags = positioned::place(
        &tree,
        &leaves,
        items,
        &positioned::Root {
            container,
            style: bs,
            origin: (cx, cy),
            size: Size { width: cw, height },
        },
        (
            column,
            align_items(&container.style).unwrap_or(AlignItems::Stretch),
            ctx.cb_h_known,
        ),
        ctx,
    );
    (frags, height)
}

// Per-item CSS `order`; non-integer / unset declarations default to 0 (matching
// Chrome's cascaded initial). Called only from `layout_flex`.
fn flex_item_order(style: &ComputedStyle) -> i32 {
    style
        .get("order")
        .and_then(|value| value.trim().parse::<i32>().ok())
        .unwrap_or(0)
}

// Return a stable-sorted-by-`order` copy of `items` when the sort actually
// changes positions, else `None` so the caller keeps the slice as-is. Keeping
// the DOM-order slice untouched on the common path avoids cloning an entire
// box subtree per flex container.
fn reorder_flex_items_by_css_order(items: &[LayoutBox]) -> Option<Vec<LayoutBox>> {
    let orders: Vec<i32> = items
        .iter()
        .map(|box_| flex_item_order(&box_.style))
        .collect();
    if orders.iter().all(|&order| order == 0) {
        return None;
    }
    let mut perm: Vec<usize> = (0..items.len()).collect();
    perm.sort_by_key(|&i| orders[i]);
    if perm
        .iter()
        .enumerate()
        .all(|(visual, &source)| visual == source)
    {
        return None;
    }
    Some(perm.into_iter().map(|i| items[i].clone()).collect())
}

#[cfg(test)]
mod coverage_tests {
    use super::*;
    thread_local! {
        pub(super) static INTRINSIC_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
    use crate::layout::boxgen::build_box_tree;
    use crate::tag::{Attr, MarkerKind, Tag};
    use crate::text::FontRegistry;
    use crate::{StyledElement, StyledNode};

    fn cs(pairs: &[(&str, &str)]) -> ComputedStyle {
        ComputedStyle::from_pairs(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())))
    }

    #[test]
    fn grid_content_alignment_accepts_uppercase_and_ignores_invalid_values() {
        assert_eq!(
            content_alignment(&cs(&[("align-content", "CENTER")])),
            Some(JustifyContent::Center)
        );
        assert_eq!(
            content_alignment(&cs(&[("align-content", "invalid")])),
            None
        );
    }

    #[test]
    fn grid_flow_keywords_are_case_insensitive_and_reject_invalid_combinations() {
        for (value, expected) in [
            ("ROW", taffy::GridAutoFlow::Row),
            ("COLUMN", taffy::GridAutoFlow::Column),
            ("dense", taffy::GridAutoFlow::RowDense),
            ("ROW DENSE", taffy::GridAutoFlow::RowDense),
            ("dense COLUMN", taffy::GridAutoFlow::ColumnDense),
            ("column row", taffy::GridAutoFlow::Row),
            ("foo dense", taffy::GridAutoFlow::Row),
            ("column column", taffy::GridAutoFlow::Row),
            ("column dense dense", taffy::GridAutoFlow::Row),
        ] {
            assert_eq!(grid_auto_flow(&cs(&[("grid-auto-flow", value)])), expected);
        }
    }

    #[test]
    fn abs_item_inset_anchors_fully_auto_horizontal_axis_to_start() {
        use crate::layout::value::{resolve_box_style, ResolveCtx};
        let ctx = ResolveCtx {
            parent_font_size: 16.0,
            cb_width: 200.0,
        };
        // No horizontal inset → `left` anchors to 0 (static start), not centered.
        let none = resolve_box_style(&cs(&[("position", "absolute")]), ctx);
        assert_eq!(
            abs_item_inset(&none).left,
            LengthPercentageAuto::length(0.0)
        );
        // Vertical stays `auto` so `align-items` can still center it.
        assert_eq!(abs_item_inset(&none).top, LengthPercentageAuto::auto());
        // An explicit horizontal inset is preserved (no start-anchor).
        let right = resolve_box_style(&cs(&[("position", "absolute"), ("right", "4px")]), ctx);
        assert_eq!(abs_item_inset(&right).left, LengthPercentageAuto::auto());
        assert_eq!(
            abs_item_inset(&right).right,
            LengthPercentageAuto::length(4.0)
        );
    }

    #[test]
    fn mixed_calc_keeps_its_pixel_offset() {
        use taffy::ResolveOrZero;
        let _scope = native_tree::CalcScope::new(None);
        let d = dim(LengthPct::Calc {
            pct: 50.0,
            px: -20.0,
        });
        assert_eq!(
            d.resolve_or_zero(Some(400.0), native_tree::resolve_for_test),
            180.0
        );
    }

    #[test]
    fn grid_line_parses_span_index_and_pair() {
        use taffy::style_helpers::{line, span};
        // unset / `auto` -> None (taffy keeps auto-placement).
        assert_eq!(grid_line(None), None);
        assert_eq!(grid_line(Some("auto")), None);
        assert_eq!(grid_line(Some("  ")), None);
        // `span N` -> a span end, auto start (nike's `grid-column:span 6`).
        assert_eq!(
            grid_line(Some("span 6")),
            Some(Line {
                start: span(6),
                end: GridPlacement::Auto
            })
        );
        // a bare line index.
        assert_eq!(
            grid_line(Some("2")),
            Some(Line {
                start: line(2),
                end: GridPlacement::Auto
            })
        );
        // the `start / end` two-value form (`3 / span 2`).
        assert_eq!(
            grid_line(Some("3 / span 2")),
            Some(Line {
                start: line(3),
                end: span(2)
            })
        );
        // an unparseable token -> Auto.
        assert_eq!(grid_placement("wat"), GridPlacement::Auto);
    }

    #[test]
    fn grid_tracks_and_zero_spans_keep_the_existing_native_bounds() {
        let limit = grid_capacity::MAX_TRACKS;
        let exact = "1px ".repeat(limit);
        let overflowing = format!("{exact} 2px");
        assert_eq!(grid_tracks(Some(&exact)).len(), limit);
        assert_eq!(grid_tracks(Some(&overflowing)), grid_tracks(Some(&exact)));
        assert_eq!(grid_placement("span 0"), GridPlacement::Auto);
        assert_eq!(grid_placement("span 1"), span(1));
    }

    #[test]
    fn align_self_maps_every_keyword() {
        // unset / `auto` -> None (defer to the container's align-items).
        assert_eq!(align_self(&cs(&[])), None);
        assert_eq!(align_self(&cs(&[("align-self", "auto")])), None);
        assert_eq!(
            align_self(&cs(&[("align-self", "center")])),
            Some(AlignItems::Center)
        );
        assert_eq!(
            align_self(&cs(&[("align-self", "flex-start")])),
            Some(AlignItems::FlexStart)
        );
        assert_eq!(
            align_self(&cs(&[("align-self", "end")])),
            Some(AlignItems::FlexEnd)
        );
        assert_eq!(
            align_self(&cs(&[("align-self", "baseline")])),
            Some(AlignItems::Baseline)
        );
        assert_eq!(
            align_self(&cs(&[("align-self", "stretch")])),
            Some(AlignItems::Stretch)
        );
    }

    #[test]
    fn justify_content_grid_is_none_when_unset() {
        // Grid leaves `justify-content` unset -> None (taffy's normal = stretch).
        assert_eq!(justify_content_grid(&cs(&[])), None);
        for value in ["normal", "stretch", "NORMAL"] {
            assert_eq!(
                justify_content_grid(&cs(&[("justify-content", value)])),
                Some(JustifyContent::Stretch)
            );
        }
        // An explicit value still maps through.
        assert_eq!(
            justify_content_grid(&cs(&[("justify-content", "center")])),
            Some(JustifyContent::Center)
        );
    }

    #[test]
    fn justify_content_value_maps_every_keyword() {
        assert_eq!(justify_content_value("flex-end"), JustifyContent::FlexEnd);
        assert_eq!(justify_content_value("end"), JustifyContent::FlexEnd);
        assert_eq!(justify_content_value("center"), JustifyContent::Center);
        assert_eq!(
            justify_content_value("space-between"),
            JustifyContent::SpaceBetween
        );
        assert_eq!(
            justify_content_value("space-around"),
            JustifyContent::SpaceAround
        );
        assert_eq!(
            justify_content_value("space-evenly"),
            JustifyContent::SpaceEvenly
        );
        assert_eq!(
            justify_content_value("flex-start"),
            JustifyContent::FlexStart
        );
        // the flex default flows through `justify_content`.
        assert_eq!(justify_content(&cs(&[])), Some(JustifyContent::FlexStart));
    }

    #[test]
    fn justify_items_maps_grid_inline_alignment() {
        // default (unset) and explicit `stretch` -> Stretch (grid item fills the cell).
        assert_eq!(justify_items(&cs(&[])), Some(AlignItems::Stretch));
        assert_eq!(
            justify_items(&cs(&[("justify-items", "stretch")])),
            Some(AlignItems::Stretch)
        );
        // `center` shrinks the item to content and centers it (google home logo).
        assert_eq!(
            justify_items(&cs(&[("justify-items", "center")])),
            Some(AlignItems::Center)
        );
        assert_eq!(
            justify_items(&cs(&[("justify-items", "start")])),
            Some(AlignItems::Start)
        );
        assert_eq!(
            justify_items(&cs(&[("justify-items", "end")])),
            Some(AlignItems::End)
        );
    }

    #[test]
    fn flex_shorthand_grow_shrink() {
        assert_eq!(flex_grow_shrink(&cs(&[])), (0.0, 1.0)); // no `flex` -> CSS initial
        assert_eq!(flex_grow_shrink(&cs(&[("flex", "none")])), (0.0, 0.0));
        assert_eq!(flex_grow_shrink(&cs(&[("flex", "auto")])), (1.0, 1.0));
        assert_eq!(flex_grow_shrink(&cs(&[("flex", "initial")])), (0.0, 1.0));
        assert_eq!(flex_grow_shrink(&cs(&[("flex", "1")])), (1.0, 1.0)); // grow 1, shrink default
        assert_eq!(flex_grow_shrink(&cs(&[("flex", "2 3")])), (2.0, 3.0));
        assert_eq!(flex_grow_shrink(&cs(&[("flex", "1 1 0%")])), (1.0, 1.0)); // basis skipped
    }

    #[test]
    fn justify_self_maps_every_keyword() {
        // unset / `auto` -> None (defer to the container's justify-items).
        assert_eq!(justify_self(&cs(&[])), None);
        assert_eq!(justify_self(&cs(&[("justify-self", "auto")])), None);
        // the start family (`start`/`flex-start`/`left`) -> Start.
        for v in ["start", "flex-start", "left"] {
            assert_eq!(
                justify_self(&cs(&[("justify-self", v)])),
                Some(AlignItems::Start)
            );
        }
        // the end family (`end`/`flex-end`/`right`) -> End.
        for v in ["end", "flex-end", "right"] {
            assert_eq!(
                justify_self(&cs(&[("justify-self", v)])),
                Some(AlignItems::End)
            );
        }
        assert_eq!(
            justify_self(&cs(&[("justify-self", "center")])),
            Some(AlignItems::Center)
        );
        // anything else -> Stretch (the item fills its track).
        assert_eq!(
            justify_self(&cs(&[("justify-self", "stretch")])),
            Some(AlignItems::Stretch)
        );
    }

    #[test]
    fn flex_shorthand_basis_resolves_every_form() {
        // `none`/`initial` use `auto`, which defers to the declared main size.
        assert_eq!(flex_shorthand_basis(&cs(&[("flex", "none")]), 16.0), None);
        // a length `<basis>` token wins (`1 1 60px` -> 60px).
        assert_eq!(
            flex_shorthand_basis(&cs(&[("flex", "1 1 60px")]), 16.0),
            Some(Dimension::length(60.0))
        );
        // a `content` `<basis>` token -> content-sized.
        assert_eq!(
            flex_shorthand_basis(&cs(&[("flex", "1 1 content")]), 16.0),
            Some(Dimension::auto())
        );
        // an explicit `auto` token defers to `width` (`None`).
        assert_eq!(
            flex_shorthand_basis(&cs(&[("flex", "1 1 auto")]), 16.0),
            None
        );
        // a numbers-only shorthand carries an implied `0` basis (CSS `flex:1` == 1 1 0%).
        assert_eq!(
            flex_shorthand_basis(&cs(&[("flex", "2 0")]), 16.0),
            Some(Dimension::percent(0.0))
        );
        // an unparsable trailing token is skipped, leaving the implied `0` basis.
        assert_eq!(
            flex_shorthand_basis(&cs(&[("flex", "1 garbage")]), 16.0),
            Some(Dimension::percent(0.0))
        );
        // no `flex` at all -> None (caller falls back to `width`).
        assert_eq!(flex_shorthand_basis(&cs(&[]), 16.0), None);
    }

    fn bs_of(pairs: &[(&str, &str)]) -> BoxStyle {
        super::super::value::resolve_box_style(
            &cs(pairs),
            ResolveCtx {
                parent_font_size: 16.0,
                cb_width: 200.0,
            },
        )
    }

    fn el(tag: &str, pairs: &[(&str, &str)], children: Vec<StyledNode>) -> StyledNode {
        let mut style = cs(pairs);
        // Chrome's `html.css` `div { display: block }` (miaskiewicz/turbo-dom#375):
        // test-built styled trees bypass the UA cascade, so a `div` without an explicit
        // display sets it here.
        if tag == "div" && style.get("display").is_none() {
            style.set("display", "block".into());
        }
        StyledNode::Element(StyledElement {
            tag: Tag::Html(tag.to_string()),
            attrs: vec![],
            style,
            children,
            source: None,
        })
    }

    fn text_item(t: &str) -> StyledNode {
        el("div", &[], vec![StyledNode::Text(t.into())])
    }

    // --- item_basis: flex-basis %, and the non-length fallback to `width` ---
    #[test]
    fn item_basis_percent_and_width_fallback() {
        // `flex-basis: 50%` -> a percentage dimension (the `strip_suffix('%')` arm).
        let s = cs(&[("flex-basis", "50%")]);
        let bs = bs_of(&[("flex-basis", "50%")]);
        assert_eq!(item_basis(&s, bs.width, 16.0), Dimension::percent(0.5_f32));

        // A basis that is neither a length nor a percentage (`min-content`) falls back
        // to the item's own `width`.
        let s = cs(&[("flex-basis", "min-content"), ("width", "77px")]);
        let bs = bs_of(&[("flex-basis", "min-content"), ("width", "77px")]);
        assert_eq!(item_basis(&s, bs.width, 16.0), Dimension::length(77.0_f32));
        let s = cs(&[("flex", "2 3 20px"), ("flex-basis", "auto")]);
        assert_eq!(
            item_basis(&s, LengthPct::Px(77.0), 16.0),
            Dimension::length(77.0)
        );
    }

    // --- item_inset: a percentage inset edge on an out-of-flow flex child ---
    #[test]
    fn item_inset_percentage_edge() {
        let bs = bs_of(&[("top", "25%"), ("left", "10%")]);
        let inset = item_inset(&bs);
        assert_eq!(inset.top, LengthPercentageAuto::percent(0.25_f32));
        assert_eq!(inset.left, LengthPercentageAuto::percent(0.10_f32));
    }

    // --- grid track keywords: min-content / max-content size to content ---
    #[test]
    fn track_of_maps_content_keywords() {
        // A `min-content`/`max-content` track must size to content, not stretch like
        // `auto` — else a `grid-template-rows:min-content` row fills the container.
        assert_eq!(
            track_of("min-content"),
            minmax(
                MinTrackSizingFunction::MIN_CONTENT,
                MaxTrackSizingFunction::MIN_CONTENT
            )
        );
        assert_eq!(
            track_of("max-content"),
            minmax(
                MinTrackSizingFunction::MAX_CONTENT,
                MaxTrackSizingFunction::MAX_CONTENT
            )
        );
        assert_eq!(track_of("auto"), TrackSizingFunction::AUTO);
        assert_eq!(
            track_of("120px"),
            TrackSizingFunction::from_length(120.0_f32)
        );
    }

    // --- grid natural width: px column tracks + gaps, else the widest item ---
    #[test]
    fn grid_natural_sums_px_tracks_and_gaps() {
        let fonts = FontRegistry::new();
        let item = |w: &'static str| el("div", &[("width", w), ("height", "1px")], vec![]);
        let grid = |pairs: &[(&str, &str)]| {
            let mut style = vec![("display", "grid")];
            style.extend_from_slice(pairs);
            let tree = build_box_tree(&[el("div", &style, vec![item("7px"), item("9px")])]);
            let BoxKind::Block(kids) = &tree.kind else {
                unreachable!()
            };
            natural_width(&kids[0], &fonts)
        };
        assert_eq!(grid(&[("grid-template-columns", "15px 25px")]), 40.0);
        assert_eq!(
            grid(&[
                ("grid-template-columns", "15px 25px"),
                ("column-gap", "3px")
            ]),
            43.0
        );
        assert_eq!(
            grid(&[("grid-template-columns", "15px 25px"), ("gap", "1px 4px")]),
            44.0
        );
        // Not all px tracks (or none): the widest item.
        assert_eq!(grid(&[("grid-template-columns", "15px 1fr")]), 9.0);
        assert_eq!(grid(&[]), 9.0);
    }

    // --- flex_natural: row sums items, column takes the widest ---
    #[test]
    fn flex_natural_row_and_column() {
        let fonts = FontRegistry::new();
        let row = build_box_tree(&[el(
            "div",
            &[("display", "flex")],
            vec![text_item("aa"), text_item("bbbb")],
        )]);
        let col = build_box_tree(&[el(
            "div",
            &[("display", "flex"), ("flex-direction", "column")],
            vec![text_item("aa"), text_item("bbbb")],
        )]);
        let rw = natural_width(&row, &fonts);
        let cw = natural_width(&col, &fonts);
        // Row lays items side by side (sum), column stacks them (widest) -> row >= col.
        assert!(rw >= cw);
        assert!(rw >= 0.0 && cw >= 0.0);
    }

    // --- a relabelled copy's measure memo is keyed by the exact probe width ---
    #[test]
    fn relabelled_measure_memo_keys_the_exact_width() {
        use crate::layout::writing::{Relabel, WritingMode};
        // Two 10px-tall inline-blocks, 50px and 50.4px wide: one line at a 100.4px
        // probe, two at 99.6px. Both round to 100, so a rounded key handed the second
        // probe the first one's height (0.7.0 review R3 #6).
        let block = |w: &str| {
            el(
                "span",
                &[
                    ("display", "inline-block"),
                    ("width", w),
                    ("height", "10px"),
                ],
                vec![],
            )
        };
        let root = build_box_tree(&[el(
            "div",
            &[("font-size", "0"), ("line-height", "0")],
            vec![block("50px"), block("50.4px")],
        )]);
        let copy = root
            .relabelled(Relabel::between(
                WritingMode::HorizontalTb,
                WritingMode::VerticalRl,
            ))
            .relabelled(Relabel::between(
                WritingMode::VerticalRl,
                WritingMode::HorizontalTb,
            ));
        assert!(copy.relabel_memo.is_copy());
        let fonts = FontRegistry::new();
        let images = crate::ImageCtx {
            resolver: &crate::NoImages,
            body_height: None,
        };
        let probe = |w: f32| {
            measure_item(
                Size {
                    width: Some(w),
                    height: None,
                },
                Size {
                    width: AvailableSpace::Definite(w),
                    height: AvailableSpace::MaxContent,
                },
                &copy,
                16.0,
                &fonts,
                &images,
                (
                    false,
                    false,
                    None,
                    None,
                    Fill {
                        width: 0.0,
                        row: false,
                        column_height: None,
                    },
                    &copy.resolved(ResolveCtx {
                        parent_font_size: 16.0,
                        cb_width: w,
                    }),
                ),
            )
            .height
        };
        assert_eq!(probe(100.4), 10.0, "one line at 100.4px");
        assert_eq!(probe(99.6), 20.0, "two lines at 99.6px");
    }

    // --- inline-block atomic contributes to a line's natural/min width ---
    #[test]
    fn inline_block_atomic_measured_in_line() {
        let fonts = FontRegistry::new();
        // `<span display:inline>` wrapping a `<span display:inline-block>text</span>`
        // -> a Lines box whose only piece is an atomic. `build_runs` drops atomics, so
        // without folding their width in, the line (and the flex cell around it)
        // measured 0 and its text overflowed (google's footer "Settings" link).
        let tree = build_box_tree(&[el(
            "span",
            &[("display", "inline")],
            vec![el(
                "span",
                &[("display", "inline-block")],
                vec![StyledNode::Text("Settings".into())],
            )],
        )]);
        let nat = natural_width(&tree, &fonts);
        let min = min_content_width(&tree, &fonts);
        assert!(
            nat > 20.0,
            "atomic line natural width should be its content, got {nat}"
        );
        assert!(
            min > 20.0,
            "atomic line min-content should be its content, got {min}"
        );
    }

    struct LogoImages;

    impl crate::image::ImageResolver for LogoImages {
        fn resolve(&self, _name: &str) -> Option<&[u8]> {
            None
        }

        fn intrinsic(&self, name: &str) -> Option<crate::image::Intrinsic> {
            let (width, height) = match name {
                "wide" => (253, 80),
                "tall" => (560, 400),
                _ => return None,
            };
            Some(crate::image::Intrinsic::new(width, height, true))
        }
    }

    #[test]
    fn row_image_measurement_keeps_constraints_ratio_and_known_width_separate() {
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &LogoImages,
            body_height: None,
        };
        for (name, expected) in [
            ("wide", (108.0, 108.0 * 80.0 / 253.0)),
            ("tall", (86.8, 62.0)),
        ] {
            let img = StyledNode::Element(StyledElement {
                tag: Tag::Html("img".into()),
                attrs: vec![Attr {
                    name: "src".into(),
                    value: name.into(),
                }],
                style: cs(&[("max-width", "80%"), ("max-height", "62px")]),
                children: vec![],
                source: None,
            });
            let tree = build_box_tree(&[el("div", &[("display", "flex")], vec![img])]);
            let BoxKind::Block(rows) = &tree.kind else {
                unreachable!()
            };
            let BoxKind::Flex(items) = &rows[0].kind else {
                unreachable!()
            };
            let measure = |width| {
                measure_item(
                    Size {
                        width,
                        height: None,
                    },
                    Size {
                        width: AvailableSpace::MaxContent,
                        height: AvailableSpace::Definite(62.0),
                    },
                    &items[0],
                    16.0,
                    &fonts,
                    &images,
                    (
                        true,
                        true,
                        None,
                        None,
                        Fill {
                            width: 135.0,
                            row: true,
                            column_height: None,
                        },
                        &items[0].resolved(ResolveCtx {
                            parent_font_size: 16.0,
                            cb_width: 135.0,
                        }),
                    ),
                )
            };
            let auto = measure(None);
            assert!((auto.width - expected.0).abs() < 0.001, "{name}: {auto:?}");
            assert!((auto.height - expected.1).abs() < 0.001, "{name}: {auto:?}");
            // The same width can be auto or known; a width-only scratch cache
            // must not substitute its unconstrained intrinsic-height result.
            assert_eq!(measure(Some(auto.width)), auto);
            let shrunk = measure(Some(54.0));
            assert_eq!(shrunk.width, 54.0);
            assert!(shrunk.height < auto.height);
            assert_eq!(measure(None), auto);
        }
    }

    #[test]
    fn image_frames_preserve_border_box_width_and_explicit_known_dimensions() {
        let images = ImageCtx {
            resolver: &LogoImages,
            body_height: None,
        };
        for (sizing, expected_width) in [("border-box", 100.0), ("content-box", 120.0)] {
            let img = StyledNode::Element(StyledElement {
                tag: Tag::Html("img".into()),
                attrs: vec![Attr {
                    name: "src".into(),
                    value: "wide".into(),
                }],
                style: cs(&[
                    ("width", "100px"),
                    ("padding", "10px"),
                    ("box-sizing", sizing),
                ]),
                children: vec![],
                source: None,
            });
            let tree = build_box_tree(&[el(
                "div",
                &[("display", "flex"), ("flex-direction", "column")],
                vec![img],
            )]);
            let BoxKind::Block(rows) = &tree.kind else {
                unreachable!()
            };
            let BoxKind::Flex(items) = &rows[0].kind else {
                unreachable!()
            };
            assert_eq!(
                replaced_probe(&items[0], &images, 16.0),
                Some(Probe::Fixed(expected_width))
            );
            let known = Size {
                width: Some(100.0),
                height: Some(80.0),
            };
            assert_eq!(
                measure_natural_image(&items[0], &images, known, (16.0, 200.0)),
                Some(Size {
                    width: 100.0,
                    height: 80.0
                })
            );
        }
    }

    #[test]
    fn cyclic_replaced_minimum_preserves_calc_frames_and_minimum_floors() {
        let image = StyledNode::Element(StyledElement {
            tag: Tag::Html("img".into()),
            attrs: vec![Attr {
                name: "src".into(),
                value: "x.png".into(),
            }],
            style: cs(&[]),
            children: vec![],
            source: None,
        });
        let tree = build_box_tree(&[el("div", &[("display", "flex")], vec![image])]);
        let BoxKind::Block(rows) = &tree.kind else {
            unreachable!()
        };
        let BoxKind::Flex(items) = &rows[0].kind else {
            unreachable!()
        };
        let image = &items[0];
        image.set_intrinsic(1000.0, Some(200.0));
        let fonts = FontRegistry::new();
        let mut style = image.resolved(ResolveCtx {
            parent_font_size: 16.0,
            cb_width: 0.0,
        });
        assert_eq!(cyclic_replaced_minimum(image, &style, &fonts), None);
        assert_eq!(cyclic_replaced_minimum(&rows[0], &style, &fonts), None);
        style.width = LengthPct::Calc {
            pct: 50.0,
            px: 30.0,
        };
        style.padding.left = 3.0;
        style.padding.right = 5.0;
        assert_eq!(cyclic_replaced_minimum(image, &style, &fonts), Some(38.0));
        style.min_width = LengthPct::Px(50.0);
        assert_eq!(cyclic_replaced_minimum(image, &style, &fonts), Some(58.0));
        style.min_height = LengthPct::Px(20.0);
        assert_eq!(cyclic_replaced_minimum(image, &style, &fonts), Some(108.0));
        style.box_sizing = BoxSizing::BorderBox;
        style.padding.top = 2.0;
        style.padding.bottom = 2.0;
        style.aspect_ratio = Some(2.0);
        assert_eq!(cyclic_replaced_minimum(image, &style, &fonts), Some(50.0));
        style.min_width = LengthPct::Px(0.0);
        style.width = LengthPct::Px(500.0);
        style.max_width = LengthPct::Pct(100.0);
        assert_eq!(cyclic_replaced_minimum(image, &style, &fonts), Some(40.0));
        style.min_height = LengthPct::Pct(100.0);
        assert_eq!(cyclic_replaced_minimum(image, &style, &fonts), Some(8.0));
        assert!(!cyclic_length(LengthPct::Calc { pct: 0.0, px: 30.0 }));
        assert_eq!(natural_width(image, &fonts), 1000.0);
    }

    // --- min_content_width: replaced image path + marker (zero) path ---
    #[test]
    fn min_content_replaced_image_and_directive() {
        let fonts = FontRegistry::new();

        // A replaced `<img src>` (no explicit width) takes the intrinsic/declared
        // branch of `min_content_width`. Wrapped as a flex item so it stays a box.
        let img = StyledNode::Element(StyledElement {
            tag: Tag::Html("img".to_string()),
            attrs: vec![Attr {
                name: "src".to_string(),
                value: "x.png".to_string(),
            }],
            style: cs(&[]),
            children: vec![],
            source: None,
        });
        let root = build_box_tree(&[el("div", &[("display", "flex")], vec![img])]);
        assert!(min_content_width(&root, &fonts) >= 0.0);

        // A marker box has zero min-content width.
        let directive = StyledNode::Element(StyledElement {
            tag: Tag::Marker(MarkerKind {
                id: 0,
                inline: true,
            }),
            attrs: vec![],
            style: cs(&[]),
            children: vec![],
            source: None,
        });
        let root = build_box_tree(&[el("div", &[("display", "flex")], vec![directive])]);
        assert_eq!(min_content_width(&root, &fonts), 0.0);
    }

    #[test]
    fn flex_factor_calculations_use_typed_dimensionless_math_and_keep_literal_validation() {
        for (text, expected) in [
            ("2", Some(2.0)),
            ("-2", None),
            ("0", Some(0.0)),
            ("calc(1 + 2)", Some(3.0)),
            ("calc(-2)", Some(0.0)),
            ("calc(1px)", None),
            ("calc(1 / 0)", None),
            ("calc(1e40)", None),
            ("NaN", None),
            ("bogus", None),
        ] {
            assert_eq!(flex_number(text), expected, "{text}");
        }
        for text in ["-0", "calc(-0)", "calc(1e-100)", "calc(-1e-100)"] {
            assert_eq!(
                flex_number(text).unwrap().to_bits(),
                0.0_f32.to_bits(),
                "{text}"
            );
        }
        assert_eq!(
            num(&cs(&[("flex-shrink", "calc(-2)")]), "flex-shrink", 1.0),
            0.0
        );
        assert_eq!(num(&cs(&[("flex-shrink", "-2")]), "flex-shrink", 1.0), 1.0);
        assert_eq!(num(&cs(&[]), "flex-grow", 0.0), 0.0);
        assert_eq!(
            flex_grow_shrink(&cs(&[("flex", "calc(2) calc(-1) 30px")])),
            (2.0, 0.0)
        );
        assert_eq!(
            flex_shorthand_basis(&cs(&[("flex", "calc(2) calc(-1) 30px")]), 16.0),
            Some(Dimension::length(30.0))
        );
    }

    #[test]
    fn iframe_row_content_minima_match_genuine_native_chrome158_controls() {
        let oracle: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/flex-674-adversarial-chrome158.json"
        ))
        .unwrap();
        let cases: Vec<_> = oracle["iframes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|case| case["minimum"] == "auto")
            .collect();
        assert_eq!(cases.len(), 16);
        for case in cases {
            let html = case["html"].as_str().unwrap();
            let (tree, snapshot, _) =
                crate::live::testing::layout(html, "", (800.0, 600.0), Some(1.0));
            for id in ["container", "target", "peer"] {
                let node = tree.get_element_by_id(id).unwrap();
                let rect = crate::cssom_view::metrics::element_geometry(
                    &snapshot,
                    crate::live::source_id(crate::live::testing::DOCUMENT, node),
                )
                .unwrap()
                .bounds;
                for (axis, actual) in [rect.x, rect.y, rect.width, rect.height]
                    .into_iter()
                    .enumerate()
                {
                    let expected = case[id]["rect"][axis].as_f64().unwrap();
                    assert!(
                        (f64::from(actual) - expected).abs() < 0.001,
                        "{} {id} axis{axis}: {actual} != {expected}",
                        case["id"]
                    );
                }
            }
        }
    }

    fn forced_floor_box(parent: &[(&str, &str)], children: Vec<StyledNode>) -> LayoutBox {
        let mut style = vec![("display", "flex"), ("width", "200px")];
        style.extend_from_slice(parent);
        build_box_tree(&[el("div", &style, children)])
    }

    fn forced_floor_value(tree: &LayoutBox) -> Option<f32> {
        let BoxKind::Block(children) = &tree.kind else {
            panic!("real block root")
        };
        let item = &children[0];
        let style = item.resolved(ResolveCtx {
            parent_font_size: DEFAULT_FONT_SIZE,
            cb_width: 0.0,
        });
        forced_row_minimum(item, &style)
    }

    fn forced_floor_child(style: &[(&str, &str)]) -> StyledNode {
        let mut pairs = vec![("width", "50px"), ("min-width", "50px")];
        pairs.extend_from_slice(style);
        el("div", &pairs, vec![])
    }

    #[test]
    fn forced_row_minimum_keeps_fixed_frames_margins_and_gap_as_one_lower_bound() {
        for (parent, child, expected) in [
            (vec![], vec![], 100.0),
            (vec![("flex-direction", "row-reverse")], vec![], 100.0),
            (vec![("gap", "9px 3px")], vec![], 103.0),
            (vec![("column-gap", "normal")], vec![], 100.0),
            (vec![("column-gap", "5px")], vec![], 105.0),
            (
                vec![],
                vec![("margin-left", "-5px"), ("margin-right", "2px")],
                94.0,
            ),
            (
                vec![],
                vec![("padding", "3px"), ("border", "2px solid black")],
                120.0,
            ),
            (
                vec![],
                vec![
                    ("padding", "3px"),
                    ("border", "2px solid black"),
                    ("box-sizing", "border-box"),
                ],
                100.0,
            ),
            (
                vec![("padding", "2px"), ("border", "3px solid black")],
                vec![],
                110.0,
            ),
        ] {
            let tree = forced_floor_box(
                &parent,
                vec![forced_floor_child(&child), forced_floor_child(&child)],
            );
            assert_eq!(
                forced_floor_value(&tree),
                Some(expected),
                "{parent:?} {child:?}"
            );
        }
        let tree = forced_floor_box(
            &[],
            vec![
                forced_floor_child(&[]),
                forced_floor_child(&[]),
                forced_floor_child(&[("position", "absolute"), ("min-width", "500px")]),
            ],
        );
        assert_eq!(forced_floor_value(&tree), Some(100.0));
        let fonts = FontRegistry::new();
        let BoxKind::Block(children) = &tree.kind else {
            panic!("block")
        };
        assert_eq!(min_content_width(&children[0], &fonts), 200.0);
        INTRINSIC_CALLS.with(|count| count.set(0));
        for _ in 0..20 {
            assert_eq!(row_min_content_width(&children[0], &fonts), 100.0);
        }
        INTRINSIC_CALLS.with(|count| assert_eq!(count.get(), 1));
        assert_eq!(min_content_width(&children[0], &fonts), 200.0);
    }

    #[test]
    fn forced_row_minimum_rejects_unproved_axes_edges_and_empty_rows() {
        for parent in [
            vec![("display", "block")],
            vec![("flex-direction", "column")],
            vec![("flex-direction", "unproved-axis")],
            vec![("flex-wrap", "unproved-wrap")],
            vec![("flex-wrap", "wrap")],
            vec![("flex-wrap", "wrap-reverse")],
            vec![("writing-mode", "vertical-rl")],
            vec![("contain", "size")],
            vec![("gap", "10%")],
            vec![("column-gap", "10%")],
            vec![("padding-left", "10%")],
        ] {
            let tree = forced_floor_box(&parent, vec![forced_floor_child(&[])]);
            assert_eq!(forced_floor_value(&tree), None, "{parent:?}");
        }
        for child in [
            vec![("min-width", "auto")],
            vec![("min-width", "50%")],
            vec![("margin-left", "auto")],
            vec![("margin-right", "10%")],
            vec![("padding-left", "10%")],
            vec![("visibility", "collapse")],
            vec![("writing-mode", "vertical-rl")],
        ] {
            let tree = forced_floor_box(&[], vec![forced_floor_child(&child)]);
            assert_eq!(forced_floor_value(&tree), None, "{child:?}");
        }
        assert_eq!(forced_floor_value(&forced_floor_box(&[], vec![])), None);
        assert_eq!(
            forced_floor_value(&forced_floor_box(
                &[],
                vec![forced_floor_child(&[("position", "absolute")])]
            )),
            None
        );
    }

    #[test]
    fn forced_row_minimum_rejects_nonfinite_and_overflowing_public_style_lengths() {
        // These are real style-map length strings, not fabricated private flags.
        for child in [
            vec![("min-width", "-1px")],
            vec![("min-width", "1e40px")],
            vec![("padding-left", "1e40px")],
            vec![
                ("min-width", "1e38px"),
                ("margin-left", "2e38px"),
                ("margin-right", "2e38px"),
            ],
        ] {
            let tree = forced_floor_box(&[], vec![forced_floor_child(&child)]);
            assert_eq!(forced_floor_value(&tree), None, "{child:?}");
        }
        let huge = [("min-width", "2e38px")];
        let tree = forced_floor_box(
            &[],
            vec![forced_floor_child(&huge), forced_floor_child(&huge)],
        );
        assert_eq!(forced_floor_value(&tree), None);
        for gap in ["-1px", "1e40px", "2e38px"] {
            let tree = forced_floor_box(
                &[("column-gap", gap)],
                vec![
                    forced_floor_child(&[]),
                    forced_floor_child(&[]),
                    forced_floor_child(&[]),
                ],
            );
            assert_eq!(forced_floor_value(&tree), None, "{gap}");
        }
        let tree = forced_floor_box(&[("padding", "2e38px")], vec![forced_floor_child(&[])]);
        assert_eq!(forced_floor_value(&tree), None);
    }

    struct RatioSvgImages;

    impl crate::image::ImageResolver for RatioSvgImages {
        fn resolve(&self, name: &str) -> Option<&[u8]> {
            (name == "ratio.svg")
                .then_some(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 3 2"/>"#)
        }

        fn intrinsic(&self, name: &str) -> Option<crate::image::Intrinsic> {
            self.resolve(name)?;
            // Public host metadata for this viewBox-only SVG; no private role flags.
            Some(crate::image::Intrinsic::ratio_only(225, 150, 1.5, true))
        }
    }

    fn measure_ratio_resource(
        row: bool,
        known: Option<f32>,
        offer: AvailableSpace,
        width: &str,
    ) -> Size<f32> {
        let image = StyledNode::Element(StyledElement {
            tag: Tag::Html("img".into()),
            attrs: vec![Attr {
                name: "src".into(),
                value: "ratio.svg".into(),
            }],
            style: cs(&[("width", width)]),
            children: vec![],
            source: None,
        });
        let tree = build_box_tree(&[el("div", &[("display", "flex")], vec![image])]);
        let BoxKind::Block(rows) = &tree.kind else {
            panic!("block")
        };
        let BoxKind::Flex(items) = &rows[0].kind else {
            panic!("flex")
        };
        let item = &items[0];
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &RatioSvgImages,
            body_height: None,
        };
        let style = item.resolved(ResolveCtx {
            parent_font_size: 16.0,
            cb_width: 120.0,
        });
        let measure = || {
            measure_item(
                Size {
                    width: known,
                    height: None,
                },
                Size {
                    width: offer,
                    height: AvailableSpace::MaxContent,
                },
                item,
                16.0,
                &fonts,
                &images,
                (
                    true,
                    true,
                    Some(1.0),
                    None,
                    Fill {
                        width: 120.0,
                        row,
                        column_height: None,
                    },
                    &style,
                ),
            )
        };
        let result = measure();
        assert_eq!(
            measure(),
            result,
            "same real resource/probe must reuse coherently"
        );
        result
    }

    #[test]
    fn min_content_resource_probes_keep_fixed_and_ratio_only_svg_dimensions() {
        for (row, known, offer, width, expected) in [
            (
                true,
                None,
                AvailableSpace::MaxContent,
                "auto",
                (120.0, 80.0),
            ),
            (
                true,
                Some(60.0),
                AvailableSpace::MaxContent,
                "auto",
                (60.0, 40.0),
            ),
            (
                false,
                None,
                AvailableSpace::Definite(90.0),
                "auto",
                (90.0, 60.0),
            ),
            (true, None, AvailableSpace::MaxContent, "90px", (90.0, 60.0)),
            (
                false,
                None,
                AvailableSpace::MaxContent,
                "90px",
                (90.0, 60.0),
            ),
        ] {
            let measured = measure_ratio_resource(row, known, offer, width);
            assert_eq!(
                (measured.width, measured.height),
                expected,
                "row={row}, known={known:?}, width={width}"
            );
        }
    }

    fn check_real_writing_flags(item: &LayoutBox) -> usize {
        if item.orthogonal_root {
            assert!(
                item.writing_root,
                "a different physical axis implies a different writing mode"
            );
        }
        let own = usize::from(item.orthogonal_root);
        let nested: usize = match &item.kind {
            BoxKind::Block(children)
            | BoxKind::Flex(children)
            | BoxKind::Grid(children)
            | BoxKind::Table(children) => children.iter().map(check_real_writing_flags).sum(),
            BoxKind::Lines(items) => items
                .iter()
                .filter_map(|item| match item {
                    InlineItem::Atomic(child) => Some(check_real_writing_flags(child)),
                    _ => None,
                })
                .sum(),
            BoxKind::Marker(_) => 0,
        };
        own + nested
    }

    #[test]
    fn intrinsic_writing_roots_keep_axis_implication_through_real_trees_and_copies() {
        use crate::layout::writing::{Relabel, WritingMode};
        let html = "<!doctype html><div style='writing-mode:vertical-rl'><div style='writing-mode:vertical-lr;display:flex'><span style='writing-mode:horizontal-tb;display:inline-block'>text</span></div></div><div style='writing-mode:sideways-rl'><div style='writing-mode:sideways-lr'>text</div></div>";
        let tree = crate::parse_html_tree(html);
        let styled = crate::style_html_tree(&tree, "", 300.0, &crate::HtmlOptions::default());
        let boxes = build_box_tree(&styled);
        let original = check_real_writing_flags(&boxes);
        assert!(original >= 2);
        for (from, to) in [
            (WritingMode::HorizontalTb, WritingMode::VerticalRl),
            (WritingMode::VerticalRl, WritingMode::HorizontalTb),
        ] {
            let copied = boxes.relabelled(Relabel::between(from, to));
            assert_eq!(check_real_writing_flags(&copied), original);
        }
    }

    #[test]
    fn intrinsic_flex_minimum_keeps_contribution_cache_and_cross_axis_separate() {
        let fonts = FontRegistry::new();
        let tree = build_box_tree(&[el(
            "div",
            &[("display", "flex")],
            vec![
                el("div", &[("width", "100px"), ("padding", "3px")], vec![]),
                el(
                    "div",
                    &[("width", "100px")],
                    vec![el("div", &[("width", "30px")], vec![])],
                ),
                el("div", &[], vec![]),
            ],
        )]);
        let BoxKind::Block(rows) = &tree.kind else {
            panic!("block root")
        };
        let BoxKind::Flex(items) = &rows[0].kind else {
            panic!("real flex items")
        };
        let framed = &items[0];
        assert_eq!(min_content_width(framed, &fonts), 106.0);
        assert_eq!(row_min_content_width(framed, &fonts), 6.0);
        // Content probes must not replace the contribution cache.
        assert_eq!(min_content_width(framed, &fonts), 106.0);
        assert_eq!(
            measure_width(None, AvailableSpace::MinContent, framed, &fonts, false),
            106.0
        );
        assert_eq!(
            measure_width(None, AvailableSpace::MinContent, framed, &fonts, true),
            6.0
        );
        assert_eq!(
            measure_width(Some(8.0), AvailableSpace::MinContent, framed, &fonts, true),
            8.0
        );
        assert_eq!(
            measure_width(None, AvailableSpace::Definite(9.0), framed, &fonts, true),
            9.0
        );
        assert_eq!(
            measure_width(None, AvailableSpace::MaxContent, framed, &fonts, true),
            106.0
        );
        assert_eq!(row_min_content_width(&items[1], &fonts), 30.0);
        assert_eq!(min_content_width(&items[1], &fonts), 100.0);
        assert_eq!(row_min_content_width(&items[2], &fonts), 0.0);
    }

    #[test]
    fn intrinsic_flex_minimum_reuses_content_in_both_query_orders_and_policy_changes() {
        let fonts = FontRegistry::new();
        for content_first in [false, true] {
            let tree = build_box_tree(&[el(
                "div",
                &[("display", "flex")],
                vec![el("div", &[("width", "100px"), ("padding", "3px")], vec![])],
            )]);
            let BoxKind::Block(rows) = &tree.kind else {
                panic!("block root")
            };
            let BoxKind::Flex(items) = &rows[0].kind else {
                panic!("flex items")
            };
            let item = &items[0];
            INTRINSIC_CALLS.with(|count| count.set(0));
            for _ in 0..20 {
                if content_first {
                    assert_eq!(row_min_content_width(item, &fonts), 6.0);
                }
                assert_eq!(min_content_width(item, &fonts), 106.0);
                assert_eq!(row_min_content_width(item, &fonts), 6.0);
            }
            INTRINSIC_CALLS.with(|count| assert_eq!(count.get(), 1));
            item.set_html_layout_policy((true, Some(2.0)));
            assert_eq!(row_min_content_width(item, &fonts), 6.0);
            INTRINSIC_CALLS.with(|count| assert_eq!(count.get(), 2));
            let units = std::sync::Arc::new(std::collections::HashMap::new());
            item.set_original_units(Some(&units));
            assert_eq!(row_min_content_width(item, &fonts), 6.0);
            INTRINSIC_CALLS.with(|count| assert_eq!(count.get(), 3));
        }
    }

    #[test]
    fn intrinsic_flex_minimum_keeps_real_ua_sized_input_and_textarea_minima() {
        fn controls<'a>(node: &'a LayoutBox, output: &mut Vec<&'a LayoutBox>) {
            if node.form_control().is_some() {
                output.push(node);
            }
            match &node.kind {
                BoxKind::Block(children)
                | BoxKind::Flex(children)
                | BoxKind::Grid(children)
                | BoxKind::Table(children) => {
                    for child in children {
                        controls(child, output);
                    }
                }
                BoxKind::Lines(items) => {
                    for item in items {
                        if let InlineItem::Atomic(child) = item {
                            controls(child, output);
                        }
                    }
                }
                BoxKind::Marker(_) => {}
            }
        }
        let fonts = FontRegistry::new();
        for content_first in [false, true] {
            let tree = crate::parse_html_tree("<!doctype html><div style='display:flex'><input style='width:auto;padding:0;border:0'><textarea style='width:auto;padding:0;border:0'></textarea></div>");
            let styled = crate::style_html_tree(&tree, "", 300.0, &crate::HtmlOptions::default());
            let boxes = build_box_tree(&styled);
            block::stamp_intrinsic_widths(&boxes, &ImageCtx::none(), &fonts);
            let mut found = Vec::new();
            controls(&boxes, &mut found);
            assert_eq!(found.len(), 2);
            for item in found {
                assert!(!item.is_replaced());
                assert_eq!(item.style.get("width"), Some("auto"));
                let resolved = item.resolved(ResolveCtx {
                    parent_font_size: 16.0,
                    cb_width: 0.0,
                });
                assert!(matches!(resolved.width, LengthPct::Px(width) if width > 0.0));
                let row = content_first.then(|| row_min_content_width(item, &fonts));
                let contribution = min_content_width(item, &fonts);
                assert!(contribution > 0.0);
                assert_eq!(
                    row.unwrap_or_else(|| row_min_content_width(item, &fonts)),
                    contribution
                );
                assert_eq!(row_min_content_width(item, &fonts), contribution);
            }
        }
    }

    #[test]
    fn intrinsic_flex_minimum_preserves_text_containment_and_replaced_content() {
        let fonts = FontRegistry::new();
        for (pairs, children) in [
            (
                vec![("width", "100px")],
                vec![StyledNode::Text("wide word".into())],
            ),
            (
                vec![("width", "100px"), ("contain", "size"), ("padding", "3px")],
                vec![el("div", &[("width", "200px")], vec![])],
            ),
        ] {
            let tree = build_box_tree(&[el(
                "div",
                &[("display", "flex")],
                vec![el("div", &pairs, children)],
            )]);
            let BoxKind::Block(rows) = &tree.kind else {
                panic!("block root")
            };
            let BoxKind::Flex(items) = &rows[0].kind else {
                panic!("flex items")
            };
            let width = row_min_content_width(&items[0], &fonts);
            if pairs.iter().any(|(name, _)| *name == "contain") {
                assert_eq!(width, 6.0);
            } else {
                assert!(width > 0.0 && width < 100.0, "{width}");
            }
        }
        let image = StyledNode::Element(StyledElement {
            tag: Tag::Html("img".into()),
            attrs: vec![Attr {
                name: "src".into(),
                value: "x.png".into(),
            }],
            style: cs(&[("width", "40px"), ("height", "20px")]),
            children: vec![],
            source: None,
        });
        let tree = build_box_tree(&[el("div", &[("display", "flex")], vec![image])]);
        let BoxKind::Block(rows) = &tree.kind else {
            panic!("block root")
        };
        let BoxKind::Flex(items) = &rows[0].kind else {
            panic!("flex items")
        };
        assert_eq!(row_min_content_width(&items[0], &fonts), 40.0);
        assert_eq!(min_content_width(&items[0], &fonts), 40.0);
    }

    // --- grid track parsers: percentage tracks and the AUTO fallbacks ---
    #[test]
    fn track_parsers_percent_and_auto_branches() {
        // An explicit percentage track.
        assert_eq!(track_of("50%"), percent(0.5_f32));
        // minmax() min side: percentage, and `fr` (not a valid min) -> AUTO.
        assert_eq!(
            min_track("50%"),
            MinTrackSizingFunction::from_percent(0.5_f32)
        );
        assert_eq!(min_track("1fr"), MinTrackSizingFunction::AUTO);
        // minmax() max side: percentage, and a non-length (`auto`) -> AUTO.
        assert_eq!(
            max_track("50%"),
            MaxTrackSizingFunction::from_percent(0.5_f32)
        );
        assert_eq!(max_track("auto"), MaxTrackSizingFunction::AUTO);
        // A full minmax() track round-trips both sides.
        assert_eq!(
            track_of("minmax(50%, 1fr)"),
            minmax(MinTrackSizingFunction::from_percent(0.5_f32), fr(1.0_f32))
        );
    }

    // --- grid-template-areas quoting: `.` cells, unbalanced quotes, strip_quoted ---
    #[test]
    fn grid_area_quoting_helpers() {
        // `.` marks an empty cell and is skipped; named cells become rectangles.
        let map = grid_areas("'a .' 'a b'");
        assert!(map.contains_key("a"));
        assert!(map.contains_key("b"));
        assert!(!map.contains_key("."));

        // An unterminated quote stops row scanning cleanly (no infinite loop).
        assert_eq!(quoted_rows("'unterminated").len(), 0);

        // `strip_quoted` drops the quoted area-row segment, keeping the track list.
        assert_eq!(strip_quoted("10px 'a b' 1fr").trim(), "10px  1fr".trim());
    }

    #[test]
    fn empty_column_solver_defers_valid_taffy_percentage_gaps() {
        let mut style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Style::default()
        };
        style.gap.height = LengthPercentage::percent(0.1);
        assert_eq!(empty_column_main_size(&[], &style, 16.0, 200.0), None);
        style.gap.height = LengthPercentage::length(10.0);
        assert_eq!(empty_column_main_size(&[], &style, 16.0, 200.0), Some(0.0));
    }

    #[test]
    fn empty_column_solver_rejects_real_content_edges_and_percent_bounds() {
        let check = |container: &[(&str, &str)], child: StyledNode| {
            let mut pairs = vec![("display", "flex"), ("flex-direction", "column")];
            pairs.extend_from_slice(container);
            let tree = build_box_tree(&[el("div", &pairs, vec![child])]);
            let BoxKind::Block(rows) = &tree.kind else {
                panic!("block root")
            };
            let BoxKind::Flex(items) = &rows[0].kind else {
                panic!("flex items")
            };
            let style = container_style(&rows[0], 200.0, 16.0, None);
            empty_column_main_size(items, &style, 16.0, 200.0)
        };
        let empty = || el("div", &[("flex-basis", "20px")], vec![]);
        assert_eq!(check(&[], empty()), Some(20.0));
        assert_eq!(check(&[], text_item("flow content")), None);
        for pairs in [
            vec![("flex-basis", "20px"), ("margin-top", "1px")],
            vec![("flex-basis", "20px"), ("aspect-ratio", "2")],
        ] {
            assert_eq!(check(&[], el("div", &pairs, vec![])), None);
        }
        for pairs in [vec![("min-height", "10%")], vec![("max-height", "50%")]] {
            assert_eq!(check(&pairs, empty()), None, "{pairs:?}");
        }
    }

    #[test]
    fn empty_flow_helpers_distinguish_inline_fixed_content_and_replaced_boxes() {
        let item = |node: StyledNode| {
            let tree = build_box_tree(&[el("div", &[("display", "flex")], vec![node])]);
            let BoxKind::Block(rows) = tree.kind else {
                panic!("block root")
            };
            let BoxKind::Flex(mut items) = rows.into_iter().next().unwrap().kind else {
                panic!("flex items")
            };
            items.remove(0)
        };
        let fixed_line = item(el(
            "div",
            &[],
            vec![
                el(
                    "span",
                    &[("display", "inline-block"), ("position", "fixed")],
                    vec![],
                ),
                el("br", &[], vec![]),
            ],
        ));
        assert!(matches!(fixed_line.kind, BoxKind::Lines(_)));
        assert!(has_fixed_out_of_flow_child(&fixed_line));
        assert!(has_only_out_of_flow_content(&fixed_line));
        let normal_line = item(text_item("normal"));
        assert!(!has_fixed_out_of_flow_child(&normal_line));
        assert!(!has_only_out_of_flow_content(&normal_line));
        let nested_flex = item(el("div", &[("display", "flex")], vec![]));
        assert!(!is_empty_flow_content(&nested_flex));
        assert!(!has_fixed_out_of_flow_child(&nested_flex));
        let image = item(StyledNode::Element(StyledElement {
            tag: Tag::Html("img".into()),
            attrs: vec![Attr {
                name: "src".into(),
                value: "x.png".into(),
            }],
            style: cs(&[]),
            children: vec![],
            source: None,
        }));
        assert!(!is_empty_flow_content(&image));
    }
}

// A test-only observer. It cannot change admission, source proof or geometry.
#[cfg(test)]
#[derive(Clone, Debug)]
pub(crate) struct NativeAllocationRecord {
    pub(crate) source: u64,
    pub(crate) path: Vec<usize>,
    pub(crate) style: ComputedStyle,
    pub(crate) epoch: u64,
    pub(crate) original: taffy::LayoutInput,
    pub(crate) derived: taffy::LayoutInput,
    pub(crate) output: taffy::LayoutOutput,
    pub(crate) root: taffy::Layout,
    pub(crate) children: Vec<(u64, Vec<usize>, taffy::Layout)>,
}

#[cfg(test)]
thread_local! {
    static NATIVE_ALLOCATION_RECORDS: std::cell::RefCell<Option<Vec<NativeAllocationRecord>>>
        = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) struct NativeAllocationRecording;

#[cfg(test)]
impl Drop for NativeAllocationRecording {
    fn drop(&mut self) {
        NATIVE_ALLOCATION_RECORDS.with(|records| drop(records.borrow_mut().take()));
    }
}

#[cfg(test)]
pub(crate) fn record_native_allocations() -> NativeAllocationRecording {
    NATIVE_ALLOCATION_RECORDS.with(|records| {
        let old = records.borrow_mut().replace(Vec::new());
        assert!(old.is_none(), "native allocation observer already active");
    });
    NativeAllocationRecording
}

#[cfg(test)]
pub(crate) fn take_native_allocations() -> Vec<NativeAllocationRecord> {
    NATIVE_ALLOCATION_RECORDS
        .with(|records| std::mem::take(records.borrow_mut().as_mut().expect("observer is active")))
}

#[cfg(test)]
fn observe_native_allocation(record: NativeAllocationRecord) {
    NATIVE_ALLOCATION_RECORDS.with(|records| {
        if let Some(records) = records.borrow_mut().as_mut() {
            records.push(record);
        }
    });
}
