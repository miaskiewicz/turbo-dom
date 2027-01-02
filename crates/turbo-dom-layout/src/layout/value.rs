//! Typed CSS value resolution (§5, §4.1). The cascade ([`ComputedStyle`]) keeps
//! values as raw strings; layout needs typed numbers. This module parses lengths,
//! colors, and keywords into the [`BoxStyle`] a box uses for layout.
//!
//! **Internal unit: CSS pixels at 96dpi.** Absolute units convert on parse
//! (`1pt = 1/72in`, `1in = 96px`); `em` resolves against the parent font size and
//! `%` against the containing-block width at resolution time.

#[path = "value_affine.rs"]
mod affine;
#[path = "value_calc.rs"]
mod calc;
pub(crate) use affine::{
    flat_css_number, flat_function_supported, flat_origin_supported, native_flat_transform,
    native_transform, planar_matrix3d, NativeTransform,
};

#[path = "value_flow.rs"]
mod flow;
pub use flow::{resolve_box_flow_style, BoxFlowStyle};

use crate::style::ComputedStyle;

/// Pixels per inch for absolute-unit conversion (the CSS reference pixel).
const DPI: f32 = 96.0;
/// The initial font size when none is inherited or set (`16px`).
pub const DEFAULT_FONT_SIZE: f32 = 16.0;

/// Four edge values (margin, padding, border widths), in px.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Edges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Edges {
    /// A uniform edge set.
    #[must_use]
    pub fn all(v: f32) -> Edges {
        Edges {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    /// Total horizontal extent (left + right).
    #[must_use]
    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    /// Total vertical extent (top + bottom).
    #[must_use]
    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

/// A `<length-percentage>` or `auto`, resolved against context as needed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LengthPct {
    Auto,
    Px(f32),
    Pct(f32),
    /// A `calc()` that mixes a percentage and an absolute offset — `pct`% + `px`px,
    /// e.g. `calc(100% - 616px)` → `{ pct: 100, px: -616 }`. Resolves once the
    /// percentage basis is known. Nike's header width and its editorial-card overlay
    /// `top`/`height` are all `calc(% ± px)`; without this they fell to `auto` and
    /// the box collapsed to the wrong size/position.
    Calc {
        pct: f32,
        px: f32,
    },
}

impl LengthPct {
    /// Resolve to px against a percentage basis, or `None` for `auto`.
    #[must_use]
    pub fn resolve(&self, basis: f32) -> Option<f32> {
        match self {
            LengthPct::Auto => None,
            LengthPct::Px(v) => Some(*v),
            LengthPct::Pct(p) => Some(p / 100.0 * basis),
            LengthPct::Calc { pct, px } => Some(pct / 100.0 * basis + px),
        }
    }
}

/// CSS `display` (the v1 subset, §4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Block,
    Inline,
    InlineBlock,
    /// `inline-table`: an atomic inline-level box with a table inside
    /// (miaskiewicz/turbo-dom#28 item 4).
    InlineTable,
    Flex,
    /// `inline-flex` / `inline-grid`: atomic inline-level flex / grid containers
    /// (miaskiewicz/turbo-dom#53).
    InlineFlex,
    Grid,
    InlineGrid,
    None,
    Table,
    TableRow,
    TableCell,
    /// `table-row-group`: a `<tbody>`'s box, grouping its rows between a
    /// `<thead>` and a `<tfoot>` without a fragment of its own. Honest
    /// counterpart to [`Display::TableHeaderGroup`] / [`Display::TableFooterGroup`]
    /// so `html_default_display`'s `"table-row-group"` fallback lands on a
    /// distinct variant instead of silently falling through to
    /// [`Display::Block`] (Review R2 layout H2).
    TableRowGroup,
    TableHeaderGroup,
    TableFooterGroup,
    /// `table-column-group`: a `<colgroup>`'s box, describing a run of
    /// columns for intrinsic sizing (CSS 2.1 §17.2 / CSS Tables 3). The
    /// current layout keeps `<colgroup>` out of row-group flow; the
    /// variant exists so the Chrome keyword maps to its own value instead
    /// of falling through to [`Display::Block`] (Review R2 layout H2;
    /// column widths are turbo-dom#419 follow-up).
    TableColumnGroup,
    /// `table-column`: a `<col>`'s box, holding width/style for one column
    /// of its parent `<colgroup>` / `<table>`. Follows the same shape as
    /// `TableColumnGroup`.
    TableColumn,
    /// `table-caption`: a caption of its parent table, laid out in the table wrapper box
    /// above or below the grid (miaskiewicz/turbo-dom#51); a block anywhere else.
    TableCaption,
    ListItem,
}

/// CSS `box-sizing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoxSizing {
    #[default]
    ContentBox,
    BorderBox,
}

/// CSS `vertical-align` (the inline/table-cell subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VAlign {
    #[default]
    Baseline,
    Sub,
    Super,
    Middle,
    Top,
    Bottom,
}

/// CSS fragmentation rule (`break-before`/`break-after`/`break-inside`;
/// CSS Fragmentation 3 §3). The paginator reads `Page`/`Avoid` for page-class
/// breaks; the multicol flow (`layout::multicol`) reads `Column`/`AvoidColumn`
/// for column-class breaks. `Avoid` is the backward-compat spelling for
/// `avoid` / `avoid-page` (§3.2 "avoid"): with no explicit `avoid-column`,
/// a plain `avoid` forbids any break at this boundary, so multicol treats it
/// as a column-avoid too (miaskiewicz/turbo-dom#398 PR-E's `kid_flags`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BreakRule {
    #[default]
    Auto,
    /// `avoid`: forbid any break (page + column) at this boundary
    /// (CSS Fragmentation 3 §4.1 "avoid").
    Avoid,
    /// `avoid-page`: forbid a page break only (§4.1).
    AvoidPage,
    /// `avoid-column`: forbid a column break at this boundary.
    AvoidColumn,
    /// `page` / `left` / `right` / `recto` / `verso` (and legacy
    /// `page-break-*: always|left|right`): force a page break here.
    Page,
    /// `column`: force a column break here.
    Column,
}

/// An RGBA color, 8 bits per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const BLACK: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };

    #[must_use]
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Rgba {
        Rgba { r, g, b, a }
    }
}

/// One border side: width (px) and color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BorderSide {
    pub width: u16,
    pub color: Option<Rgba>,
}

/// The four border sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BorderEdges {
    pub top: BorderSide,
    pub right: BorderSide,
    pub bottom: BorderSide,
    pub left: BorderSide,
}

impl BorderEdges {
    /// Whether any side has a non-zero width, i.e. the border paints something
    /// (html2pdf's tagged-PDF emitter uses it to decide if a box is decoration).
    #[must_use]
    pub fn any_visible(&self) -> bool {
        self.top.width > 0 || self.right.width > 0 || self.bottom.width > 0 || self.left.width > 0
    }

    /// Border widths as plain px [`Edges`].
    #[must_use]
    pub fn widths(&self) -> Edges {
        Edges {
            top: f32::from(self.top.width),
            right: f32::from(self.right.width),
            bottom: f32::from(self.bottom.width),
            left: f32::from(self.left.width),
        }
    }
}

// --------------------------------------------------------------------------
// length parsing
// --------------------------------------------------------------------------

/// A parsed length before `em`/`%` resolution.
#[derive(Debug, Clone, Copy, PartialEq)]
enum RawLength {
    Abs(f32),
    Em(f32),
    /// `rem` — relative to the ROOT font size, not the parent's (unlike `em`).
    Rem(f32),
    Pct(f32),
}

fn unit_factor(unit: &str) -> Option<f32> {
    match unit {
        "px" | "" => Some(1.0),
        "pt" => Some(DPI / 72.0),
        "pc" => Some(DPI / 6.0),
        "in" => Some(DPI),
        "cm" => Some(DPI / 2.54),
        "mm" => Some(DPI / 25.4),
        _ => None,
    }
}

fn split_unit(s: &str) -> (&str, &str) {
    let bytes = s.as_bytes();
    // An exponent (`3.40282e+38px`, how a huge length serializes) is part of the number:
    // `e`, an optional sign, then a digit.
    let exponent = |i: usize| {
        let digits = match bytes.get(i + 1) {
            Some(b'+' | b'-') => i + 2,
            _ => i + 1,
        };
        i > 0 && bytes.get(digits).is_some_and(u8::is_ascii_digit)
    };
    let end = s
        .char_indices()
        .find(|&(i, c)| (c.is_ascii_alphabetic() && !(c == 'e' && exponent(i))) || c == '%')
        .map_or(s.len(), |(i, _)| i);
    (&s[..end], &s[end..])
}

fn parse_raw(s: &str) -> Option<RawLength> {
    let t = s.trim();
    let (num, unit) = split_unit(t);
    let value: f32 = num.parse().ok()?;
    match unit {
        "%" => Some(RawLength::Pct(value)),
        "em" => Some(RawLength::Em(value)),
        "rem" => Some(RawLength::Rem(value)),
        // Viewport-percentage units resolve to px against the layout viewport now
        // (they carry no dependency on the containing block) — `100vh` on a hero /
        // full-screen section gives it a real height instead of failing to parse.
        "vw" | "vh" | "vmin" | "vmax" => Some(RawLength::Abs(viewport_len(value, unit))),
        u => unit_factor(u).map(|f| RawLength::Abs(value * f)),
    }
}

/// A viewport-percentage length (`vw`/`vh`/`vmin`/`vmax`) as px against the current
/// layout viewport (`1vh` = 1% of viewport height, `vmin`/`vmax` the smaller/larger
/// axis).
fn viewport_len(value: f32, unit: &str) -> f32 {
    let (vw, vh) = crate::style::viewport_px();
    let basis = match unit {
        "vw" => vw,
        "vh" => vh,
        "vmin" => vw.min(vh),
        _ => vw.max(vh),
    };
    value / 100.0 * basis
}

fn raw_to_px(raw: RawLength, font_size: f32, basis: f32) -> f32 {
    match raw {
        RawLength::Abs(v) => v,
        RawLength::Em(v) => v * font_size,
        // `rem` is root-relative: the root element's computed font size (the initial
        // 16px outside a document; see `style::root_font_scope`).
        RawLength::Rem(v) => v * crate::style::root_font_px(),
        RawLength::Pct(p) => p / 100.0 * basis,
    }
}

/// Evaluate typed arithmetic, accepting only a length without percentages here.
fn eval_calc_px(s: &str, font_size: f32) -> Option<f32> {
    match calc::parse(s, font_size)? {
        LengthPct::Px(px) => Some(px),
        _ => None,
    }
}

/// Parse an absolute/`em` length (or `calc()` thereof) to px (no `%`); used for
/// font-relative values.
#[must_use]
pub fn parse_px(s: &str, font_size: f32) -> Option<f32> {
    if let Some(px) = eval_calc_px(s, font_size) {
        return Some(px);
    }
    match parse_raw(s)? {
        RawLength::Pct(_) => None,
        raw => Some(raw_to_px(raw, font_size, 0.0)),
    }
}

fn eval_calc_length(s: &str, font_size: f32) -> Option<LengthPct> {
    calc::parse(s, font_size)
}

/// Collapse summed (`%`, px) parts to the narrowest [`LengthPct`]: pure-px → `Px`,
/// pure-`%` → `Pct`, otherwise the mixed `Calc`.
fn length_pct_from_parts(pct: f32, px: f32) -> LengthPct {
    if pct == 0.0 {
        LengthPct::Px(px)
    } else if px == 0.0 {
        LengthPct::Pct(pct)
    } else {
        LengthPct::Calc { pct, px }
    }
}

/// Parse `aspect-ratio` (the `<ratio>` form) to width÷height. Accepts `W`, `W/H`,
/// or `W / H` (spaces optional); `auto`, `0`, or a non-positive ratio yield `None`.
/// The optional `auto` keyword alongside a ratio (`auto 16/9`) keeps the ratio.
fn parse_aspect_ratio(s: &str) -> Option<f32> {
    let t = s.trim().to_ascii_lowercase();
    let body = t.strip_prefix("auto").unwrap_or(&t).trim();
    let (w, h) = ratio_terms(body)?;
    (w > 0.0 && h > 0.0).then_some(w / h)
}

/// The `(width, height)` of an `aspect-ratio` `<ratio>`: `W/H`, or a lone `W`
/// (height defaults to 1). `None` if either side isn't a number.
fn ratio_terms(t: &str) -> Option<(f32, f32)> {
    match t.split_once('/') {
        Some((w, h)) => Some((w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?)),
        None => Some((t.parse::<f32>().ok()?, 1.0)),
    }
}

/// Parse a `<length-percentage>`/`auto` into a [`LengthPct`].
#[must_use]
pub fn parse_length_pct(s: &str, font_size: f32) -> Option<LengthPct> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(LengthPct::Auto);
    }
    if let Some(lp) = eval_calc_length(t, font_size) {
        return Some(lp);
    }
    match parse_raw(t)? {
        RawLength::Pct(p) => Some(LengthPct::Pct(p)),
        RawLength::Abs(v) => Some(LengthPct::Px(v)),
        RawLength::Em(v) => Some(LengthPct::Px(v * font_size)),
        RawLength::Rem(v) => Some(LengthPct::Px(v * crate::style::root_font_px())),
    }
}

// --------------------------------------------------------------------------
// color parsing
// --------------------------------------------------------------------------

/// The CSS Color 4 named colors (§6.1), sorted by name, with Chrome 156's sRGB values.
const NAMED_COLORS: [(&str, (u8, u8, u8)); 148] = [
    ("aliceblue", (240, 248, 255)),
    ("antiquewhite", (250, 235, 215)),
    ("aqua", (0, 255, 255)),
    ("aquamarine", (127, 255, 212)),
    ("azure", (240, 255, 255)),
    ("beige", (245, 245, 220)),
    ("bisque", (255, 228, 196)),
    ("black", (0, 0, 0)),
    ("blanchedalmond", (255, 235, 205)),
    ("blue", (0, 0, 255)),
    ("blueviolet", (138, 43, 226)),
    ("brown", (165, 42, 42)),
    ("burlywood", (222, 184, 135)),
    ("cadetblue", (95, 158, 160)),
    ("chartreuse", (127, 255, 0)),
    ("chocolate", (210, 105, 30)),
    ("coral", (255, 127, 80)),
    ("cornflowerblue", (100, 149, 237)),
    ("cornsilk", (255, 248, 220)),
    ("crimson", (220, 20, 60)),
    ("cyan", (0, 255, 255)),
    ("darkblue", (0, 0, 139)),
    ("darkcyan", (0, 139, 139)),
    ("darkgoldenrod", (184, 134, 11)),
    ("darkgray", (169, 169, 169)),
    ("darkgreen", (0, 100, 0)),
    ("darkgrey", (169, 169, 169)),
    ("darkkhaki", (189, 183, 107)),
    ("darkmagenta", (139, 0, 139)),
    ("darkolivegreen", (85, 107, 47)),
    ("darkorange", (255, 140, 0)),
    ("darkorchid", (153, 50, 204)),
    ("darkred", (139, 0, 0)),
    ("darksalmon", (233, 150, 122)),
    ("darkseagreen", (143, 188, 143)),
    ("darkslateblue", (72, 61, 139)),
    ("darkslategray", (47, 79, 79)),
    ("darkslategrey", (47, 79, 79)),
    ("darkturquoise", (0, 206, 209)),
    ("darkviolet", (148, 0, 211)),
    ("deeppink", (255, 20, 147)),
    ("deepskyblue", (0, 191, 255)),
    ("dimgray", (105, 105, 105)),
    ("dimgrey", (105, 105, 105)),
    ("dodgerblue", (30, 144, 255)),
    ("firebrick", (178, 34, 34)),
    ("floralwhite", (255, 250, 240)),
    ("forestgreen", (34, 139, 34)),
    ("fuchsia", (255, 0, 255)),
    ("gainsboro", (220, 220, 220)),
    ("ghostwhite", (248, 248, 255)),
    ("gold", (255, 215, 0)),
    ("goldenrod", (218, 165, 32)),
    ("gray", (128, 128, 128)),
    ("green", (0, 128, 0)),
    ("greenyellow", (173, 255, 47)),
    ("grey", (128, 128, 128)),
    ("honeydew", (240, 255, 240)),
    ("hotpink", (255, 105, 180)),
    ("indianred", (205, 92, 92)),
    ("indigo", (75, 0, 130)),
    ("ivory", (255, 255, 240)),
    ("khaki", (240, 230, 140)),
    ("lavender", (230, 230, 250)),
    ("lavenderblush", (255, 240, 245)),
    ("lawngreen", (124, 252, 0)),
    ("lemonchiffon", (255, 250, 205)),
    ("lightblue", (173, 216, 230)),
    ("lightcoral", (240, 128, 128)),
    ("lightcyan", (224, 255, 255)),
    ("lightgoldenrodyellow", (250, 250, 210)),
    ("lightgray", (211, 211, 211)),
    ("lightgreen", (144, 238, 144)),
    ("lightgrey", (211, 211, 211)),
    ("lightpink", (255, 182, 193)),
    ("lightsalmon", (255, 160, 122)),
    ("lightseagreen", (32, 178, 170)),
    ("lightskyblue", (135, 206, 250)),
    ("lightslategray", (119, 136, 153)),
    ("lightslategrey", (119, 136, 153)),
    ("lightsteelblue", (176, 196, 222)),
    ("lightyellow", (255, 255, 224)),
    ("lime", (0, 255, 0)),
    ("limegreen", (50, 205, 50)),
    ("linen", (250, 240, 230)),
    ("magenta", (255, 0, 255)),
    ("maroon", (128, 0, 0)),
    ("mediumaquamarine", (102, 205, 170)),
    ("mediumblue", (0, 0, 205)),
    ("mediumorchid", (186, 85, 211)),
    ("mediumpurple", (147, 112, 219)),
    ("mediumseagreen", (60, 179, 113)),
    ("mediumslateblue", (123, 104, 238)),
    ("mediumspringgreen", (0, 250, 154)),
    ("mediumturquoise", (72, 209, 204)),
    ("mediumvioletred", (199, 21, 133)),
    ("midnightblue", (25, 25, 112)),
    ("mintcream", (245, 255, 250)),
    ("mistyrose", (255, 228, 225)),
    ("moccasin", (255, 228, 181)),
    ("navajowhite", (255, 222, 173)),
    ("navy", (0, 0, 128)),
    ("oldlace", (253, 245, 230)),
    ("olive", (128, 128, 0)),
    ("olivedrab", (107, 142, 35)),
    ("orange", (255, 165, 0)),
    ("orangered", (255, 69, 0)),
    ("orchid", (218, 112, 214)),
    ("palegoldenrod", (238, 232, 170)),
    ("palegreen", (152, 251, 152)),
    ("paleturquoise", (175, 238, 238)),
    ("palevioletred", (219, 112, 147)),
    ("papayawhip", (255, 239, 213)),
    ("peachpuff", (255, 218, 185)),
    ("peru", (205, 133, 63)),
    ("pink", (255, 192, 203)),
    ("plum", (221, 160, 221)),
    ("powderblue", (176, 224, 230)),
    ("purple", (128, 0, 128)),
    ("rebeccapurple", (102, 51, 153)),
    ("red", (255, 0, 0)),
    ("rosybrown", (188, 143, 143)),
    ("royalblue", (65, 105, 225)),
    ("saddlebrown", (139, 69, 19)),
    ("salmon", (250, 128, 114)),
    ("sandybrown", (244, 164, 96)),
    ("seagreen", (46, 139, 87)),
    ("seashell", (255, 245, 238)),
    ("sienna", (160, 82, 45)),
    ("silver", (192, 192, 192)),
    ("skyblue", (135, 206, 235)),
    ("slateblue", (106, 90, 205)),
    ("slategray", (112, 128, 144)),
    ("slategrey", (112, 128, 144)),
    ("snow", (255, 250, 250)),
    ("springgreen", (0, 255, 127)),
    ("steelblue", (70, 130, 180)),
    ("tan", (210, 180, 140)),
    ("teal", (0, 128, 128)),
    ("thistle", (216, 191, 216)),
    ("tomato", (255, 99, 71)),
    ("turquoise", (64, 224, 208)),
    ("violet", (238, 130, 238)),
    ("wheat", (245, 222, 179)),
    ("white", (255, 255, 255)),
    ("whitesmoke", (245, 245, 245)),
    ("yellow", (255, 255, 0)),
    ("yellowgreen", (154, 205, 50)),
];

fn named_color(name: &str) -> Option<Rgba> {
    if name == "transparent" {
        return Some(Rgba::new(0, 0, 0, 0));
    }
    let index = NAMED_COLORS
        .binary_search_by(|(known, _)| known.cmp(&name))
        .ok()?;
    let (r, g, b) = NAMED_COLORS[index].1;
    Some(Rgba::new(r, g, b, 255))
}

fn hex_pair(s: &str) -> Option<u8> {
    u8::from_str_radix(s, 16).ok()
}

fn parse_hex3(h: &str) -> Option<Rgba> {
    let dup = |c: &str| hex_pair(&format!("{c}{c}"));
    Some(Rgba::new(
        dup(&h[0..1])?,
        dup(&h[1..2])?,
        dup(&h[2..3])?,
        255,
    ))
}

fn parse_hex6(h: &str) -> Option<Rgba> {
    Some(Rgba::new(
        hex_pair(&h[0..2])?,
        hex_pair(&h[2..4])?,
        hex_pair(&h[4..6])?,
        255,
    ))
}

fn parse_hex8(h: &str) -> Option<Rgba> {
    let mut c = parse_hex6(&h[0..6])?;
    c.a = hex_pair(&h[6..8])?;
    Some(c)
}

fn parse_hex(h: &str) -> Option<Rgba> {
    match h.len() {
        3 => parse_hex3(h),
        6 => parse_hex6(h),
        8 => parse_hex8(h),
        _ => None,
    }
}

fn channel(part: &str) -> Option<u8> {
    let v: f32 = part.trim().parse().ok()?;
    Some(v.round().clamp(0.0, 255.0) as u8)
}

fn alpha_channel(part: &str) -> Option<u8> {
    let v: f32 = part.trim().parse().ok()?;
    Some((v * 255.0).round().clamp(0.0, 255.0) as u8)
}

fn nth_channel(parts: &[&str], i: usize) -> Option<u8> {
    channel(parts.get(i)?)
}

fn parse_rgb_parts(parts: &[&str]) -> Option<Rgba> {
    Some(Rgba::new(
        nth_channel(parts, 0)?,
        nth_channel(parts, 1)?,
        nth_channel(parts, 2)?,
        255,
    ))
}

fn parse_rgb_fn(inner: &str) -> Option<Rgba> {
    let parts: Vec<&str> = inner.split([',', '/']).collect();
    let rgb = parse_rgb_parts(&parts)?;
    let a = match parts.get(3) {
        Some(p) => alpha_channel(p)?,
        None => 255,
    };
    Some(Rgba { a, ..rgb })
}

fn paren_inner(s: &str) -> Option<&str> {
    s.trim().strip_prefix('(')?.strip_suffix(')')
}

fn rgb_inner(t: &str) -> Option<&str> {
    let body = t.strip_prefix("rgba").or_else(|| t.strip_prefix("rgb"))?;
    paren_inner(body)
}

/// Parse a CSS color (`#rgb`/`#rrggbb`/`#rrggbbaa`, `rgb()`/`rgba()`, or a small
/// named set). Returns `None` for an unrecognized value. `cmyk(...)` is accepted
/// only inside a style/layout entry run with `accept_cmyk` (see
/// [`parse_color_with`]).
#[must_use]
pub fn parse_color(s: &str) -> Option<Rgba> {
    parse_color_with(s, accept_cmyk())
}

/// [`parse_color`] with explicit `cmyk(...)` acceptance (print colour): a
/// `cmyk(c, m, y, k)` value maps to its device-equivalent RGB.
#[must_use]
pub fn parse_color_with(s: &str, accept_cmyk: bool) -> Option<Rgba> {
    let t = s.trim();
    if let Some(hex) = t.strip_prefix('#') {
        return parse_hex(hex);
    }
    if let Some(inner) = rgb_inner(t) {
        return parse_rgb_fn(inner);
    }
    if accept_cmyk {
        if let Some(cmyk) = parse_cmyk(t) {
            return Some(cmyk);
        }
    }
    named_color(&t.to_ascii_lowercase())
}

// `cmyk(...)` acceptance (print colour) is a per-call option of the style and
// layout entries (`StyleOptions::accept_cmyk` / `LayoutOptions::accept_cmyk`).
// Colours are parsed deep inside cascade validation and box-style resolution, so
// the entry installs the flag for its own duration as a scoped thread-local (the
// same mechanism the media viewport uses) instead of threading it through every
// resolver; it is off everywhere else.
thread_local!(static ACCEPT_CMYK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

fn accept_cmyk() -> bool {
    ACCEPT_CMYK.with(std::cell::Cell::get)
}

/// Restores the previous `cmyk(...)` acceptance when dropped.
pub(crate) struct CmykScope(bool);

impl Drop for CmykScope {
    fn drop(&mut self) {
        ACCEPT_CMYK.with(|flag| flag.set(self.0));
    }
}

/// Accept (`true`) or reject `cmyk(...)` colours until the returned guard drops.
pub(crate) fn cmyk_scope(accept: bool) -> CmykScope {
    CmykScope(ACCEPT_CMYK.with(|flag| flag.replace(accept)))
}

/// Parse a `cmyk(c, m, y, k)` functional colour into the nearest [`Rgba`]
/// (`print-color`, AC-7.x). The four components are percentages or 0..=1
/// fractions. Layout is RGB-internal, so we store the device-equivalent RGB; the
/// emitter (`emit::color::set_fill`) converts it back to `DeviceCMYK` so the page
/// stream carries CMYK ink. Round-trips exactly for the achromatic and primary
/// inks print stylesheets use.
fn parse_cmyk(s: &str) -> Option<Rgba> {
    let inner = paren_inner(s.strip_prefix("cmyk")?)?;
    let [c, m, y, k] = cmyk_components(inner)?;
    let to_byte = |ink: f32| ((1.0 - ink) * (1.0 - k) * 255.0).round() as u8;
    Some(Rgba::new(to_byte(c), to_byte(m), to_byte(y), 255))
}

/// Parse the four CMYK components from the `(...)` inner text, or `None` unless
/// exactly four valid components are present.
fn cmyk_components(inner: &str) -> Option<[f32; 4]> {
    let mut out = [0.0_f32; 4];
    let mut seen = 0;
    for token in inner.split([',', '/']) {
        let slot = out.get_mut(seen)?;
        *slot = cmyk_component(token.trim())?;
        seen += 1;
    }
    (seen == 4).then_some(out)
}

/// One CMYK component: a `NN%` percentage or a bare `0..=1` fraction, clamped.
fn cmyk_component(token: &str) -> Option<f32> {
    let value = match token.strip_suffix('%') {
        Some(pct) => pct.trim().parse::<f32>().ok()? / 100.0,
        None => token.parse::<f32>().ok()?,
    };
    Some(value.clamp(0.0, 1.0))
}

// --------------------------------------------------------------------------
// resolved box style
// --------------------------------------------------------------------------

/// CSS `position` scheme. `Static` is normal flow; the rest establish the box's
/// relationship to a containing block (and, for non-`Static`, a stacking
/// context when paired with a `z-index`). `Sticky` is treated as `Relative` for
/// layout (no scroll container in a paged/snapshot render).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

impl Position {
    /// Whether the box is taken out of normal flow (`absolute`/`fixed`).
    #[must_use]
    pub fn is_out_of_flow(self) -> bool {
        matches!(self, Position::Absolute | Position::Fixed)
    }
}

/// CSS `float`. A floated box is pulled out of block flow and packed to the left
/// or right edge; following in-flow content clears below the float row (a
/// pragmatic model — no per-line text wrap around a float).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Float {
    #[default]
    None,
    Left,
    Right,
}

/// The fully typed style a box uses for layout, resolved from a [`ComputedStyle`].
#[derive(Debug, Clone, PartialEq)]
pub struct BoxStyle {
    pub display: Display,
    /// CSS `position` scheme (was `position_relative: bool`).
    pub position: Position,
    /// Inset offsets (`top`/`right`/`bottom`/`left`); `Auto` when unset.
    pub inset_top: LengthPct,
    pub inset_right: LengthPct,
    pub inset_bottom: LengthPct,
    pub inset_left: LengthPct,
    /// `z-index` paint order within the stacking context; `None` = `auto`.
    pub z_index: Option<i32>,
    /// CSS `float` (packs the box to the left/right edge, out of block flow).
    pub float: Float,
    pub margin: Edges,
    pub padding: Edges,
    pub border: BorderEdges,
    pub width: LengthPct,
    pub height: LengthPct,
    pub min_width: LengthPct,
    pub max_width: LengthPct,
    pub min_height: LengthPct,
    pub max_height: LengthPct,
    /// `aspect-ratio` as width÷height (e.g. `16/9` → 1.777, `1` → 1.0), `None` for
    /// `auto`. When the height is auto, the box derives it from its content width so
    /// a padding-boxed media tile (Nike's square editorial cards) is sized by ratio
    /// instead of collapsing to a `min-height` fallback.
    pub aspect_ratio: Option<f32>,
    /// The `border-*-radius` of each corner in CSS order (top-left, top-right,
    /// bottom-right, bottom-left), logical corners mapped to physical ones; `%` resolve
    /// against the border box at layout (miaskiewicz/turbo-dom#253; it was one value).
    pub border_radius: [CornerRadius; 4],
    pub box_sizing: BoxSizing,
    pub font_families: Vec<String>,
    pub font_size: f32,
    pub font_weight: u16,
    pub italic: bool,
    pub color: Rgba,
    pub line_height: Option<f32>,
    pub text_align: crate::text::Align,
    /// Whether `text_align` is a legacy `-webkit-center` / `-webkit-right` /
    /// `-webkit-left` value (UA `center`, `align` attributes): only those also align the
    /// box's block-level children (miaskiewicz/turbo-dom#69).
    pub legacy_align: bool,
    /// `direction: rtl`: the box's inline start is its right edge, so it places its
    /// block-level children from the right and `text-align: start` aligns right
    /// (miaskiewicz/turbo-dom#190).
    pub rtl: bool,
    pub white_space: crate::text::WhiteSpace,
    pub letter_spacing: f32,
    pub vertical_align: VAlign,
    pub break_before: BreakRule,
    pub break_after: BreakRule,
    pub break_inside_avoid: bool,
    pub orphans: u8,
    pub widows: u8,
    pub background: Option<Rgba>,
    /// `box-shadow` first/topmost layer (outer or inset), or `None`.
    pub box_shadow: Option<super::fragment::BoxShadow>,
    /// A `linear-gradient(...)` / `repeating-linear-gradient(...)` background image, or
    /// `None`. Its stops resolve against the box or tile it paints
    /// ([`GradientSpec::resolve`]; miaskiewicz/turbo-dom#264).
    pub background_gradient: Option<GradientSpec>,
    /// A CSS 2D `transform` — the linear part `[a,b,c,d]` plus the translate
    /// components (kept as `<length-percentage>` so a `%` translate resolves against
    /// the box's own size at layout). `None` for `none`/unparsable/3D-only.
    pub transform: Option<RawTransform>,
    /// `transform-origin` as `(x, y)` `<length-percentage>` from the box's top-left
    /// (keywords mapped: `left`/`top`=0%, `center`=50%, `right`/`bottom`=100%).
    /// Resolved against the box size at layout; the CSS default is `50% 50%`.
    pub transform_origin: (LengthPct, LengthPct),
    /// CSS `opacity` clamped to `0..=1` (a `<number>` or `<percentage>`; `1` when
    /// absent or unparsable): the box and its subtree paint as one group at this
    /// alpha, and `< 1` makes a stacking context (miaskiewicz/turbo-dom#206).
    pub opacity: f32,
}

/// A parsed CSS 2D transform before its `%` translate is resolved: the linear
/// matrix part `[a, b, c, d]` (`matrix(a,b,c,d,·,·)`) and the two translate offsets
/// (`e`/`f`), which may be `%` of the box size. Layout resolves the translate and
/// combines it into the full `[a,b,c,d,e,f]` matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawTransform {
    pub linear: [f32; 4],
    pub tx: LengthPct,
    pub ty: LengthPct,
}

/// Context for resolving font-relative and percentage values.
#[derive(Debug, Clone, Copy)]
pub struct ResolveCtx {
    pub parent_font_size: f32,
    pub cb_width: f32,
}

/// Resolve only the font size, with the same inheritance and relative-unit
/// semantics used by [`resolve_box_style`], without resolving the other box facts.
#[must_use]
pub fn resolve_font_size(s: &ComputedStyle, parent: f32) -> f32 {
    let Some(raw) = s.get("font-size") else {
        return parent;
    };
    match parse_raw(raw) {
        Some(r) => raw_to_px(r, parent, parent),
        None => parent,
    }
}

/// The resolved `display` keyword (needed at box-generation time, before widths
/// are known). An absolutely positioned (`absolute` / `fixed`) or floated box is
/// blockified (CSS 2.1 §9.7, as Chrome computes it): an inline-level or internal
/// table display becomes `block`, `inline-table` becomes `table`
/// (miaskiewicz/turbo-surf#31; floats and `inline-table`: miaskiewicz/turbo-dom#28
/// item 4).
#[must_use]
pub fn display_of(s: &ComputedStyle) -> Display {
    let display = specified_display(s);
    if position_of(s).is_out_of_flow() || float_of(s) != Float::None {
        blockified(display)
    } else {
        display
    }
}

/// The CSS 2.1 §9.7 blockification of `display` (the inline-level and internal
/// table values become `block`, `inline-table` / `inline-flex` / `inline-grid` become
/// `table` / `flex` / `grid`; `none`, `flex`, `grid`, `table` and `list-item` stay).
fn blockified(display: Display) -> Display {
    match display {
        Display::InlineTable => Display::Table,
        Display::InlineFlex => Display::Flex,
        Display::InlineGrid => Display::Grid,
        Display::Inline
        | Display::InlineBlock
        | Display::TableRow
        | Display::TableCell
        | Display::TableRowGroup
        | Display::TableHeaderGroup
        | Display::TableFooterGroup
        | Display::TableColumnGroup
        | Display::TableColumn
        | Display::TableCaption => Display::Block,
        other => other,
    }
}

/// The `display` keyword as specified (before blockification). Chrome's CSS initial
/// value is `inline`: an unknown HTML element (`HTMLUnknownElement`, e.g. `<xform>`)
/// takes it, like every element without a UA or author `display` rule. Known HTML
/// block elements pick up `display: block` from the UA stylesheet rules in
/// [`UA_CSS`](crate::style::UA_CSS) and `LIVE_UA`, so their behaviour is unchanged
/// (miaskiewicz/turbo-dom#375).
fn specified_display(s: &ComputedStyle) -> Display {
    match s.get("display").unwrap_or("inline").trim() {
        "inline" => Display::Inline,
        "inline-block" => Display::InlineBlock,
        "flex" => Display::Flex,
        "inline-flex" => Display::InlineFlex,
        "grid" => Display::Grid,
        "inline-grid" => Display::InlineGrid,
        "none" => Display::None,
        "table" => Display::Table,
        "inline-table" => Display::InlineTable,
        "table-row" => Display::TableRow,
        "table-cell" => Display::TableCell,
        "table-row-group" => Display::TableRowGroup,
        "table-header-group" => Display::TableHeaderGroup,
        "table-footer-group" => Display::TableFooterGroup,
        "table-column-group" => Display::TableColumnGroup,
        "table-column" => Display::TableColumn,
        "table-caption" => Display::TableCaption,
        "list-item" => Display::ListItem,
        _ => Display::Block,
    }
}

/// The four offsets (`top`, `right`, `bottom`, `left`) of an absolutely positioned box's
/// `clip: rect(…)` (CSS 2.1 §11.1.2), each a `Px` length or `Auto` (commas optional, `em`
/// against the box's font size). `None` when it does not clip: `clip: auto`, an invalid
/// value (a percentage is invalid), or a box that is not absolutely positioned (`clip`
/// does not apply). Shared by layout (the fragment's [`ClipRect`]) and hit testing
/// (miaskiewicz/turbo-dom#28 item 1, #52).
///
/// [`ClipRect`]: super::fragment::ClipRect
pub(crate) fn clip_offsets(style: &ComputedStyle) -> Option<[LengthPct; 4]> {
    if !position_of(style).is_out_of_flow() {
        return None;
    }
    let font = font_px(style);
    let offsets: Option<Vec<LengthPct>> = rect_args(style.get("clip")?)?
        .iter()
        .map(|edge| clip_offset(edge, font))
        .collect();
    offsets?.try_into().ok()
}

/// One `rect()` offset: `auto` or a length (a `<shape>` offset is a length: a percentage
/// is invalid).
fn clip_offset(edge: &str, font: f32) -> Option<LengthPct> {
    parse_length_pct(edge, font).filter(|o| matches!(o, LengthPct::Auto | LengthPct::Px(_)))
}

/// The four arguments of a `rect(…)` value, separated by commas and/or white space.
fn rect_args(value: &str) -> Option<[&str; 4]> {
    let inner = value.trim().strip_prefix("rect(")?.strip_suffix(')')?;
    let edges: Vec<&str> = inner
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|edge| !edge.is_empty())
        .collect();
    edges.try_into().ok()
}

/// A box's font size in px (`em` clip offsets), the 16px initial value when unknown.
fn font_px(style: &ComputedStyle) -> f32 {
    style
        .get("font-size")
        .and_then(|value| match parse_length_pct(value, DEFAULT_FONT_SIZE) {
            Some(LengthPct::Px(px)) => Some(px),
            _ => None,
        })
        .unwrap_or(DEFAULT_FONT_SIZE)
}

/// The region of a `width` x `height` border box an absolutely positioned box's
/// `clip: rect()` keeps, from the border box's top-left (`auto` = the edge; empty when an
/// edge passes its opposite one), `scale`d (a live layout's `zoom`). `None`: no clip.
#[cfg(test)]
pub(crate) fn clip_region(
    style: &ComputedStyle,
    width: f32,
    height: f32,
    scale: f32,
) -> Option<super::fragment::ClipRect> {
    clip_region_with_inset(style, width, height, scale, false)
}

/// The `allow_inset` flag requires an HTML border-box reference.
pub(crate) fn clip_region_with_inset(
    style: &ComputedStyle,
    width: f32,
    height: f32,
    scale: f32,
    allow_inset: bool,
) -> Option<super::fragment::ClipRect> {
    let legacy = clip_offsets(style).map(|[top, right, bottom, left]| {
        let at = |offset: LengthPct, auto: f32| match offset {
            LengthPct::Px(px) => px * scale,
            _ => auto,
        };
        let (top, right) = (at(top, 0.0), at(right, width));
        let (bottom, left) = (at(bottom, height), at(left, 0.0));
        super::fragment::ClipRect {
            x: left,
            y: top,
            width: (right - left).max(0.0),
            height: (bottom - top).max(0.0),
            radii: super::fragment::BorderRadii::ZERO,
        }
    });
    let inset = allow_inset
        .then(|| {
            inset_clip_region(style, width, height, scale)
                .or_else(|| ellipse_clip_region(style, width, height, scale))
                .or_else(|| rectangular_shape_clip_region(style, width, height, scale))
                .or_else(|| polygon_clip(style, width, height, scale).map(|polygon| polygon.bounds))
        })
        .flatten();
    match (legacy, inset) {
        (None, clip) | (clip, None) => clip,
        (Some(a), Some(b)) => {
            // A rounded inset intersected with legacy clip needs two independent masks.
            if b.radii.is_rounded() {
                return Some(a);
            }
            let x = a.x.max(b.x);
            let y = a.y.max(b.y);
            Some(super::fragment::ClipRect {
                x,
                y,
                width: ((a.x + a.width).min(b.x + b.width) - x).max(0.0),
                height: ((a.y + a.height).min(b.y + b.height) - y).max(0.0),
                radii: super::fragment::BorderRadii::ZERO,
            })
        }
    }
}

// Split bounded CSS components while preserving whitespace and slash inside
// nested calculation functions. Only CSS whitespace is accepted.
fn clip_ascii(ch: char) -> bool {
    ch.is_ascii() && (!ch.is_ascii_control() || matches!(ch, '\t' | '\n' | '\r' | '\u{c}'))
}

fn clip_depth(depth: u8, ch: char) -> Option<u8> {
    match ch {
        '(' => depth.checked_add(1).filter(|depth| *depth <= 64),
        ')' => depth.checked_sub(1),
        _ => Some(depth),
    }
}

fn clip_components(value: &str) -> Option<Vec<&str>> {
    if value.len() > 1024 {
        return None;
    }
    let mut depth = 0u8;
    let mut start = None;
    let mut result = Vec::new();
    for (index, ch) in value.char_indices() {
        if !clip_ascii(ch) {
            return None;
        }
        if matches!(ch, ' ' | '\t' | '\n' | '\r' | '\u{c}') && depth == 0 {
            if let Some(first) = start.take() {
                result.push(&value[first..index]);
            }
            continue;
        }
        start.get_or_insert(index);
        depth = clip_depth(depth, ch)?;
    }
    if depth != 0 {
        return None;
    }
    clip_component_tail(&mut result, value, start);
    Some(result)
}

fn clip_component_tail<'a>(result: &mut Vec<&'a str>, value: &'a str, start: Option<usize>) {
    if let Some(first) = start {
        result.push(&value[first..]);
    }
}

fn clip_length(value: &str, font: f32) -> Option<LengthPct> {
    if value
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("calc("))
    {
        return parse_length_pct(value, font);
    }
    let mut input = cssparser::ParserInput::new(value);
    let mut parser = cssparser::Parser::new(&mut input);
    let token = parser.next().ok()?.clone();
    parser.expect_exhausted().ok()?;
    match token {
        cssparser::Token::Number { value: 0.0, .. } => Some(LengthPct::Px(0.0)),
        cssparser::Token::Dimension { .. } | cssparser::Token::Percentage { .. } => {
            parse_length_pct(value, font)
        }
        _ => None,
    }
}

fn clip_radius_halves(value: &str) -> Option<(&str, &str)> {
    let mut depth = 0u8;
    let mut slash = None;
    for (index, ch) in value.char_indices() {
        match ch {
            '(' => {
                depth = depth.checked_add(1)?;
                if depth > 64 {
                    return None;
                }
            }
            ')' => {
                depth = depth.checked_sub(1)?;
            }
            '/' if depth == 0 && slash.replace(index).is_some() => return None,
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    Some(slash.map_or((value, value), |index| {
        (&value[..index], &value[index + 1..])
    }))
}

fn clip_round_parts(tokens: Vec<&str>) -> Option<(Vec<&str>, Option<String>)> {
    let mut parts = tokens.into_iter();
    let mut values = Vec::new();
    let mut round = None;
    while let Some(part) = parts.next() {
        if part.eq_ignore_ascii_case("round") {
            round = Some(parts.collect::<Vec<_>>().join(" "));
            break;
        }
        if values.len() == 4 {
            return None;
        }
        values.push(part);
    }
    Some((values, round))
}

fn clip_four_edges(offsets: &[LengthPct]) -> Option<[LengthPct; 4]> {
    Some(match offsets {
        [a] => [*a, *a, *a, *a],
        [a, b] => [*a, *b, *a, *b],
        [a, b, c] => [*a, *b, *c, *b],
        [a, b, c, d] => [*a, *b, *c, *d],
        _ => return None,
    })
}

fn inset_clip_geometry(
    edges: [LengthPct; 4],
    width: f32,
    height: f32,
    resolve: impl Fn(LengthPct, f32) -> Option<f32>,
) -> Option<(f32, f32, f32, f32)> {
    let [top, right, bottom, left] = [
        resolve(edges[0], height)?,
        resolve(edges[1], width)?,
        resolve(edges[2], height)?,
        resolve(edges[3], width)?,
    ];
    let w = (width - left - right).max(0.0);
    let h = (height - top - bottom).max(0.0);
    if !w.is_finite() || !h.is_finite() {
        return None;
    }
    Some((left, top, w, h))
}

fn inset_clip_edges(style: &ComputedStyle) -> Option<([LengthPct; 4], Option<String>)> {
    let css_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
    let value = style.get("clip-path")?.trim_matches(css_space);
    let inner = value.strip_prefix("inset(")?.strip_suffix(')')?;
    if inner.len() > 1024 {
        return None;
    }
    let tokens = clip_components(inner)?;
    let (offset_tokens, round) = clip_round_parts(tokens)?;
    let parse = |edge: &str| clip_length(edge, font_px(style));
    let offsets: Vec<_> = offset_tokens
        .into_iter()
        .map(parse)
        .collect::<Option<_>>()?;
    let edges = clip_four_edges(&offsets)?;
    Some((edges, round))
}

// Border-box inset with CSS corner-radius lists. Reference boxes, calc()
// tokens and other shapes remain unsupported.
fn inset_clip_region(
    style: &ComputedStyle,
    width: f32,
    height: f32,
    scale: f32,
) -> Option<super::fragment::ClipRect> {
    let (edges, round) = inset_clip_edges(style)?;
    let resolve = |value: LengthPct, basis: f32| {
        match value {
            // tarpaulin::unreachable: clip_length emits only Px Pct or Calc lengths
            LengthPct::Auto => None,
            LengthPct::Px(px) => Some(px * scale),
            LengthPct::Pct(pct) => Some(pct * basis / 100.0),
            LengthPct::Calc { pct, px } => Some(pct * basis / 100.0 + px * scale),
        }
        .filter(|value| value.is_finite())
    };
    let (left, top, w, h) = inset_clip_geometry(edges, width, height, resolve)?;
    let radii = rounded_shape_radii(round.as_deref(), style, (width, height), scale, (w, h))?;
    Some(super::fragment::ClipRect {
        x: left,
        y: top,
        width: w,
        height: h,
        radii,
    })
}

fn rounded_shape_radii(
    round: Option<&str>,
    style: &ComputedStyle,
    reference: (f32, f32),
    scale: f32,
    used: (f32, f32),
) -> Option<super::fragment::BorderRadii> {
    let Some(value) = round else {
        return Some(super::fragment::BorderRadii::ZERO);
    };
    let (horizontal, vertical) = clip_radius_halves(value)?;
    let list = |value: &str, basis: f32| -> Option<[f32; 4]> {
        let values: Vec<_> = clip_components(value)?
            .into_iter()
            .take(5)
            .map(|value| {
                let length = clip_length(value, font_px(style))?;
                let result = match length {
                    LengthPct::Px(px) => px * scale,
                    LengthPct::Pct(pct) => pct * basis / 100.0,
                    LengthPct::Calc { pct, px } => pct * basis / 100.0 + px * scale,
                    // tarpaulin::unreachable: clip_length emits only Px Pct or Calc lengths
                    LengthPct::Auto => return None,
                };
                (result.is_finite() && result >= 0.0).then_some(result)
            })
            .collect::<Option<_>>()?;
        match values.as_slice() {
            [a] => Some([*a, *a, *a, *a]),
            [a, b] => Some([*a, *b, *a, *b]),
            [a, b, c] => Some([*a, *b, *c, *b]),
            [a, b, c, d] => Some([*a, *b, *c, *d]),
            _ => None,
        }
    };
    let horizontal = list(horizontal, reference.0)?;
    let vertical = list(vertical, reference.1)?;
    Some(
        super::fragment::BorderRadii::from_corners(std::array::from_fn(|i| {
            super::fragment::CornerRadii {
                h: horizontal[i],
                v: vertical[i],
            }
        }))
        .fit(used.0, used.1),
    )
}

fn xywh_geometry(
    [a, b, c, d]: [&str; 4],
    width: f32,
    height: f32,
    length: impl Fn(&str, f32, f32) -> Option<f32>,
) -> Option<(f32, f32, f32, f32)> {
    let x = length(a, width, 0.0)?;
    let y = length(b, height, 0.0)?;
    let w = length(c, width, 0.0)?;
    let h = length(d, height, 0.0)?;
    if w < 0.0 || h < 0.0 {
        return None;
    }
    Some((x, y, w, h))
}

fn rect_edge_geometry(
    [a, b, c, d]: [&str; 4],
    width: f32,
    height: f32,
    length: impl Fn(&str, f32, f32) -> Option<f32>,
) -> Option<(f32, f32, f32, f32)> {
    let top = length(a, height, 0.0)?;
    let right = length(b, width, width)?;
    let bottom = length(c, height, height)?;
    let left = length(d, width, 0.0)?;
    Some((left, top, (right - left).max(0.0), (bottom - top).max(0.0)))
}

fn rectangular_shape_geometry(
    [a, b, c, d]: [&str; 4],
    xywh: bool,
    width: f32,
    height: f32,
    length: impl Fn(&str, f32, f32) -> Option<f32>,
) -> Option<(f32, f32, f32, f32)> {
    if xywh {
        xywh_geometry([a, b, c, d], width, height, length)
    } else {
        rect_edge_geometry([a, b, c, d], width, height, length)
    }
}

fn clip_shape_inner<'a>(value: &'a str, first: &str, second: &str) -> Option<(&'a str, bool)> {
    if let Some(inner) = value.strip_prefix(first).and_then(|v| v.strip_suffix(')')) {
        Some((inner, true))
    } else {
        Some((value.strip_prefix(second)?.strip_suffix(')')?, false))
    }
}

fn rectangular_shape_parts(
    style: &ComputedStyle,
    scale: f32,
) -> Option<([&str; 4], bool, Option<String>)> {
    let css_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
    let value = style.get("clip-path")?.trim_matches(css_space);
    let (inner, xywh) = clip_shape_inner(value, "xywh(", "rect(")?;
    if inner.len() > 1024 || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let tokens = clip_components(inner)?;
    let (values, rounded) = clip_round_parts(tokens)?;
    let [a, b, c, d]: [&str; 4] = values.try_into().ok()?;
    Some(([a, b, c, d], xywh, rounded))
}

// CSS basic-shape rect()/xywh(), with the same corner resolution as inset().
// Unsupported calc and position forms remain unrepresented.
fn rectangular_shape_clip_region(
    style: &ComputedStyle,
    width: f32,
    height: f32,
    scale: f32,
) -> Option<super::fragment::ClipRect> {
    let ([a, b, c, d], xywh, rounded) = rectangular_shape_parts(style, scale)?;
    let length = |value: &str, basis: f32, auto: f32| -> Option<f32> {
        if !xywh && value.eq_ignore_ascii_case("auto") {
            return Some(auto);
        }
        let value = match clip_length(value, font_px(style))? {
            LengthPct::Px(px) => px * scale,
            LengthPct::Pct(pct) => pct * basis / 100.0,
            LengthPct::Calc { pct, px } => pct * basis / 100.0 + px * scale,
            // tarpaulin::unreachable: clip_length emits only Px Pct or Calc lengths
            LengthPct::Auto => return None,
        };
        (value.is_finite() && value.abs() <= 1_000_000.0).then_some(value)
    };
    let (left, top, w, h) = rectangular_shape_geometry([a, b, c, d], xywh, width, height, length)?;
    if !w.is_finite() || !h.is_finite() {
        return None;
    }
    let radii = rounded_shape_radii(rounded.as_deref(), style, (width, height), scale, (w, h))?;
    Some(super::fragment::ClipRect {
        x: left,
        y: top,
        width: w,
        height: h,
        radii,
    })
}

/// A bounded CSS polygon, retained without a full computed-style map.
#[derive(Clone, Debug, PartialEq)]
pub struct PolygonSpec {
    points: Vec<[LengthPct; 2]>,
    contour_starts: Vec<usize>,
    curves: Vec<Option<[[f32; 2]; 2]>>,
    even_odd: bool,
    path_zoom: Option<f32>,
    approximate_arc: bool,
}

/// A resolved polygon clip in the source border-box coordinate space.
#[derive(Clone, Debug, PartialEq)]
pub struct PolygonClip {
    pub points: Vec<[f32; 2]>,
    /// Inclusive starting vertex of each closed fill contour.
    pub contour_starts: Vec<usize>,
    /// Cubic controls aligned with ending vertices.
    pub curves: Vec<Option<[[f32; 2]; 2]>>,
    pub even_odd: bool,
    /// Whether this path contains a bounded arc approximation.
    pub approximate_arc: bool,
    pub bounds: super::fragment::ClipRect,
}

impl PolygonSpec {
    /// A fail-closed marker for a polygon without a unique reference box.
    #[must_use]
    pub fn unavailable() -> Self {
        Self {
            points: Vec::new(),
            contour_starts: Vec::new(),
            curves: Vec::new(),
            even_odd: false,
            path_zoom: None,
            approximate_arc: false,
        }
    }

    /// Whether this polygon alone accounts for the native rectangular clip.
    #[must_use]
    pub fn matches_clip_bounds(
        &self,
        clip: super::fragment::ClipRect,
        width: f32,
        height: f32,
    ) -> bool {
        self.resolve(width, height, 1.0)
            .is_some_and(|polygon| polygon.bounds == clip)
    }

    /// Number of stored polygon vertices.
    #[must_use]
    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    /// Whether this shape contains an arc approximation needing paint-scale proof.
    #[must_use]
    pub fn has_approximate_arc(&self) -> bool {
        self.approximate_arc
    }

    /// Number of retained contour start indices.
    #[must_use]
    pub fn contour_count(&self) -> usize {
        self.contour_starts.len()
    }

    /// Number of retained curve slots.
    #[must_use]
    pub fn curve_slot_count(&self) -> usize {
        self.curves.len()
    }

    /// Resolve percentages against the reference box and lengths at `scale`.
    #[must_use]
    pub fn resolve(&self, width: f32, height: f32, scale: f32) -> Option<PolygonClip> {
        if !width.is_finite() || !height.is_finite() || !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let scale = self.path_zoom.unwrap_or(scale);
        let resolve = |length: LengthPct, basis: f32| -> Option<f32> {
            let value = match length {
                LengthPct::Px(px) => px * scale,
                LengthPct::Pct(pct) => pct * basis / 100.0,
                LengthPct::Calc { pct, px } => pct * basis / 100.0 + px * scale,
                // tarpaulin::unreachable: polygon and path parsers never retain Auto lengths
                LengthPct::Auto => return None,
            };
            (value.is_finite() && value.abs() <= 1_000_000.0).then_some(value)
        };
        let (points, [mut left, mut top, mut right, mut bottom]) =
            polygon_resolved_points(&self.points, width, height, resolve)?;
        let curves: Option<Vec<_>> = self
            .curves
            .iter()
            .map(|curve| match curve {
                None => Some(None),
                Some(pair) => {
                    let a = [pair[0][0] * scale, pair[0][1] * scale];
                    let b = [pair[1][0] * scale, pair[1][1] * scale];
                    a.iter()
                        .chain(b.iter())
                        .all(|v| v.is_finite() && v.abs() <= 1_000_000.0)
                        .then_some(Some([a, b]))
                }
            })
            .collect();
        let curves = curves?;
        if curves.iter().any(Option::is_some) {
            [left, top, right, bottom] =
                polygon_curve_bounds(&points, &curves, &self.contour_starts);
        }
        if self.approximate_arc {
            left = (left - 0.007_812_5).next_down();
            top = (top - 0.007_812_5).next_down();
            right = (right + 0.007_812_5).next_up();
            bottom = (bottom + 0.007_812_5).next_up();
        }
        Some(PolygonClip {
            points,
            contour_starts: self.contour_starts.clone(),
            curves,
            even_odd: self.even_odd,
            approximate_arc: self.approximate_arc,
            bounds: super::fragment::ClipRect {
                x: left,
                y: top,
                width: polygon_bound_extent(right - left, self.approximate_arc, &self.curves),
                height: polygon_bound_extent(bottom - top, self.approximate_arc, &self.curves),
                radii: super::fragment::BorderRadii::ZERO,
            },
        })
    }
}

fn polygon_bound_extent(
    extent: f32,
    approximate_arc: bool,
    curves: &[Option<[[f32; 2]; 2]>],
) -> f32 {
    if approximate_arc || curves.iter().any(Option::is_some) {
        extent.next_up()
    } else {
        extent
    }
}

fn polygon_resolved_points(
    source: &[[LengthPct; 2]],
    width: f32,
    height: f32,
    resolve: impl Fn(LengthPct, f32) -> Option<f32>,
) -> Option<(Vec<[f32; 2]>, [f32; 4])> {
    let mut points = Vec::with_capacity(source.len());
    let mut left = f32::INFINITY;
    let mut top = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    let mut bottom = f32::NEG_INFINITY;
    for [x, y] in source {
        let (x, y) = (resolve(*x, width)?, resolve(*y, height)?);
        left = left.min(x);
        right = right.max(x);
        top = top.min(y);
        bottom = bottom.max(y);
        points.push([x, y]);
    }
    if points.is_empty() {
        return None;
    }
    Some((points, [left, top, right, bottom]))
}

fn polygon_curve_bounds(
    points: &[[f32; 2]],
    curves: &[Option<[[f32; 2]; 2]>],
    contour_starts: &[usize],
) -> [f32; 4] {
    use kurbo::Shape;
    let mut path = kurbo::BezPath::new();
    for (contour, &start) in contour_starts.iter().enumerate() {
        let end = contour_starts
            .get(contour + 1)
            .copied()
            .unwrap_or(points.len());
        if end.saturating_sub(start) < 2 {
            continue;
        }
        path.move_to((f64::from(points[start][0]), f64::from(points[start][1])));
        for i in start + 1..end {
            let endp = (f64::from(points[i][0]), f64::from(points[i][1]));
            if let Some([a, b]) = curves[i] {
                path.curve_to(
                    (f64::from(a[0]), f64::from(a[1])),
                    (f64::from(b[0]), f64::from(b[1])),
                    endp,
                );
            } else {
                path.line_to(endp);
            }
        }
        path.close_path();
    }
    let bounds = path.bounding_box();
    let left = (bounds.x0 as f32).next_down();
    let top = (bounds.y0 as f32).next_down();
    let right = (bounds.x1 as f32).next_up();
    let bottom = (bounds.y1 as f32).next_up();
    [left, top, right, bottom]
}

// Fixed polynomial and bisection routines avoid relying on platform libm
// accuracy in the bounded non-cardinal arc conversion below. Under IEEE-754
// round-to-nearest, the Taylor remainder on [-pi, pi] is below 3e-21 and
// accumulated arithmetic error is below 1e-12. For normalized endpoint ratio
// in [0.01, 0.99], radius 1..64, and integer coordinates within 512, the
// square-root bisection and center arithmetic bound center error to 3.2e-8
// per axis. The dot/acos bisection (including both axes and its factor of two)
// bounds angle error to 7e-7 radians. Independent sample angles avoid drift;
// one extra chord covers segment-count rounding. Each sample has <0.0001px
// f64 error per axis. Under the static-paint origin bound, f32 conversion and
// addition add <0.00025px per axis. Their 2D error plus the 0.00630px maximum
// sagitta stays below 1/128px. The separate cardinal path still uses platform
// trigonometry. SVG and unproved transforms/scales remain gated.
fn arc_sin_cos(mut x: f64) -> (f64, f64) {
    if x > std::f64::consts::PI {
        x -= std::f64::consts::TAU;
    }
    if x < -std::f64::consts::PI {
        x += std::f64::consts::TAU;
    }
    let x2 = -x * x;
    let (mut sin, mut cos, mut st, mut ct) = (x, 1.0, x, 1.0);
    for n in 1..=16 {
        let n = f64::from(n);
        st *= x2 / ((2.0 * n) * (2.0 * n + 1.0));
        ct *= x2 / ((2.0 * n - 1.0) * (2.0 * n));
        sin += st;
        cos += ct;
    }
    (sin, cos)
}

fn arc_sqrt(value: f64) -> f64 {
    let (mut low, mut high) = (0.0, 10.0);
    for _ in 0..52 {
        let mid = (low + high) * 0.5;
        if mid * mid < value {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) * 0.5
}

fn arc_acos(value: f64) -> f64 {
    let (mut low, mut high) = (0.0, std::f64::consts::PI);
    for _ in 0..48 {
        let mid = (low + high) * 0.5;
        if arc_sin_cos(mid).1 > value {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) * 0.5
}

// Curved commands retain cubic controls. Hit testing remains unavailable.
fn path_clip_data(inner: &str) -> Option<&str> {
    let quote = inner.as_bytes().first().copied()?;
    if !matches!(quote, b'\'' | b'"') || inner.as_bytes().last() != Some(&quote) || inner.len() < 2
    {
        return None;
    }
    let data = &inner[1..inner.len() - 1];
    if data.contains('\\') || data.contains(char::from(quote)) {
        return None;
    }
    Some(data)
}

#[derive(Default)]
struct PathClipState {
    points: Vec<[LengthPct; 2]>,
    contour_starts: Vec<usize>,
    curves: Vec<Option<[[f32; 2]; 2]>>,
    current: [f64; 2],
    origin: [f64; 2],
    started: bool,
    closed: bool,
    approximate_arc: bool,
    previous_cubic: Option<[f64; 2]>,
    previous_quadratic: Option<[f64; 2]>,
}

type PathControls = Option<[[f64; 2]; 2]>;
type PathEndpoint = ([f64; 2], PathControls, Option<[f64; 2]>, Option<[f64; 2]>);

fn valid_arc_radii(rx: f64, ry: f64, rotation: f64) -> Option<()> {
    if !rx.is_finite() || !ry.is_finite() || !rotation.is_finite() || rx < 0.0 || ry < 0.0 {
        return None;
    }
    Some(())
}

fn bounded_arc_radii(rx: f64, ry: f64) -> bool {
    (1.0..=64.0).contains(&rx)
        && (1.0..=64.0).contains(&ry)
        && rx.fract() == 0.0
        && ry.fract() == 0.0
}

fn bounded_arc_input(
    (rx, ry): (f64, f64),
    (x_axis_rotation, rotation): (f64, f64),
    zoom: f32,
    current: [f64; 2],
    end: [f64; 2],
) -> Option<()> {
    if zoom != 1.0
        || !bounded_arc_radii(rx, ry)
        || x_axis_rotation.abs() > 360.0
        || (rotation != 0.0 && rotation != 90.0)
        || current
            .iter()
            .chain(end.iter())
            .any(|v| !v.is_finite() || v.fract() != 0.0 || v.abs() > 512.0)
    {
        return None;
    }
    Some(())
}

fn arc_requires_samples(rx: f64, ry: f64, current: [f64; 2], end: [f64; 2]) -> bool {
    rx != 0.0 && ry != 0.0 && end != current
}

#[derive(Clone, Copy)]
struct PathArc {
    abs: bool,
    rx: f64,
    ry: f64,
    x_axis_rotation: f64,
    large_arc: bool,
    sweep: bool,
    x: f64,
    y: f64,
}

type ArcSampling = ([f64; 2], f64, f64, usize);

impl PathClipState {
    fn push_segment(&mut self, segment: svgtypes::PathSegment, zoom: f32) -> Option<()> {
        use svgtypes::PathSegment;
        if matches!(segment, PathSegment::ClosePath { .. }) {
            if !self.started {
                // tarpaulin::unreachable: successful path parser always emits initial MoveTo
                return None;
            }
            self.current = self.origin;
            self.previous_cubic = None;
            self.previous_quadratic = None;
            self.closed = true;
            return Some(());
        }
        let is_move = matches!(segment, PathSegment::MoveTo { .. });
        if !is_move && !self.started {
            // tarpaulin::unreachable: PathParser requires first segment MoveTo and self.started never resets
            return None;
        }
        self.restart_contour(is_move)?;
        let (point, controls, next_cubic, next_quadratic) = self.segment_point(segment, zoom)?;
        self.push_endpoint(is_move, (point, controls, next_cubic, next_quadratic))
    }

    fn push_endpoint(
        &mut self,
        is_move: bool,
        (point, controls, next_cubic, next_quadratic): PathEndpoint,
    ) -> Option<()> {
        if point
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 1_000_000.0)
        {
            return None;
        }
        if is_move {
            self.contour_starts.push(self.points.len());
            self.origin = point;
            self.started = true;
        }
        if controls
            .iter()
            .flatten()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > 1_000_000.0)
        {
            return None;
        }
        self.curves
            .push(controls.map(|pair| pair.map(|p| p.map(|v| v as f32))));
        self.current = point;
        self.previous_cubic = next_cubic;
        self.previous_quadratic = next_quadratic;
        self.closed = false;
        self.points.push([
            LengthPct::Px(point[0] as f32),
            LengthPct::Px(point[1] as f32),
        ]);
        Some(())
    }

    fn restart_contour(&mut self, is_move: bool) -> Option<()> {
        if self.closed && !is_move {
            self.contour_starts.push(self.points.len());
            self.points.push([
                LengthPct::Px(self.current[0] as f32),
                LengthPct::Px(self.current[1] as f32),
            ]);
            self.curves.push(None);
            if self.points.len() >= 256 {
                return None;
            }
        }
        Some(())
    }

    fn segment_point(&mut self, segment: svgtypes::PathSegment, zoom: f32) -> Option<PathEndpoint> {
        use svgtypes::PathSegment;
        let mut controls = None;
        let mut next_cubic = None;
        let mut next_quadratic = None;
        let point = match segment {
            PathSegment::CurveTo {
                abs,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let fix = |x: f64, y: f64| {
                    if abs {
                        [x, y]
                    } else {
                        [self.current[0] + x, self.current[1] + y]
                    }
                };
                let a = fix(x1, y1);
                let b = fix(x2, y2);
                controls = Some([a, b]);
                next_cubic = Some(b);
                fix(x, y)
            }
            PathSegment::Quadratic { abs, x1, y1, x, y } => {
                let fix = |x: f64, y: f64| {
                    if abs {
                        [x, y]
                    } else {
                        [self.current[0] + x, self.current[1] + y]
                    }
                };
                let q = fix(x1, y1);
                let end = fix(x, y);
                next_quadratic = Some(q);
                controls = Some([
                    [
                        self.current[0] + (q[0] - self.current[0]) * 2.0 / 3.0,
                        self.current[1] + (q[1] - self.current[1]) * 2.0 / 3.0,
                    ],
                    [
                        end[0] + (q[0] - end[0]) * 2.0 / 3.0,
                        end[1] + (q[1] - end[1]) * 2.0 / 3.0,
                    ],
                ]);
                end
            }
            PathSegment::SmoothCurveTo { abs, x2, y2, x, y } => {
                let fix = |x: f64, y: f64| {
                    if abs {
                        [x, y]
                    } else {
                        [self.current[0] + x, self.current[1] + y]
                    }
                };
                let a = self.previous_cubic.map_or(self.current, |p| {
                    [2.0 * self.current[0] - p[0], 2.0 * self.current[1] - p[1]]
                });
                let b = fix(x2, y2);
                controls = Some([a, b]);
                next_cubic = Some(b);
                fix(x, y)
            }
            PathSegment::SmoothQuadratic { abs, x, y } => {
                let q = self.previous_quadratic.map_or(self.current, |p| {
                    [2.0 * self.current[0] - p[0], 2.0 * self.current[1] - p[1]]
                });
                let end = if abs {
                    [x, y]
                } else {
                    [self.current[0] + x, self.current[1] + y]
                };
                controls = Some([
                    [
                        self.current[0] + (q[0] - self.current[0]) * 2.0 / 3.0,
                        self.current[1] + (q[1] - self.current[1]) * 2.0 / 3.0,
                    ],
                    [
                        end[0] + (q[0] - end[0]) * 2.0 / 3.0,
                        end[1] + (q[1] - end[1]) * 2.0 / 3.0,
                    ],
                ]);
                next_quadratic = Some(q);
                end
            }
            PathSegment::EllipticalArc {
                abs,
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => self.arc_point(
                PathArc {
                    abs,
                    rx,
                    ry,
                    x_axis_rotation,
                    large_arc,
                    sweep,
                    x,
                    y,
                },
                zoom,
            )?,
            PathSegment::MoveTo { abs, x, y } | PathSegment::LineTo { abs, x, y } => {
                if abs {
                    [x, y]
                } else {
                    [self.current[0] + x, self.current[1] + y]
                }
            }
            PathSegment::HorizontalLineTo { abs, x } => {
                [if abs { x } else { self.current[0] + x }, self.current[1]]
            }
            PathSegment::VerticalLineTo { abs, y } => {
                [self.current[0], if abs { y } else { self.current[1] + y }]
            }
            // tarpaulin::unreachable: ClosePath already continues before this segment match
            PathSegment::ClosePath { .. } => return None,
        };
        Some((point, controls, next_cubic, next_quadratic))
    }

    fn arc_point(&mut self, arc: PathArc, zoom: f32) -> Option<[f64; 2]> {
        let PathArc {
            abs,
            rx,
            ry,
            x_axis_rotation,
            large_arc,
            sweep,
            x,
            y,
        } = arc;
        valid_arc_radii(rx, ry, x_axis_rotation)?;
        let end = if abs {
            [x, y]
        } else {
            [self.current[0] + x, self.current[1] + y]
        };
        let rotation = x_axis_rotation.rem_euclid(180.0);
        let (rx, ry) = if rotation == 90.0 { (ry, rx) } else { (rx, ry) };
        if arc_requires_samples(rx, ry, self.current, end) {
            bounded_arc_input(
                (rx, ry),
                (x_axis_rotation, rotation),
                zoom,
                self.current,
                end,
            )?;
            let sampling = self.arc_sampling((rx, ry), end, large_arc, sweep)?;
            self.append_arc_points((rx, ry), sampling)?;
            self.approximate_arc = true;
        }
        Some(end)
    }

    fn append_arc_points(
        &mut self,
        (rx, ry): (f64, f64),
        (center, angle, sweep_angle, segments): ArcSampling,
    ) -> Option<()> {
        // Each chord spans at most pi/112 radians, for a deviation
        // under 0.00630px. Bounds leave over 0.001px for rounding.
        for i in 1..segments {
            if self.points.len() >= 255 {
                return None;
            }
            let theta = sweep_angle * (i as f64) / (segments as f64);
            let point = if angle.is_nan() {
                let u = [
                    (self.current[0] - center[0]) / rx,
                    (self.current[1] - center[1]) / ry,
                ];
                let (sin, cos) = arc_sin_cos(theta);
                [
                    center[0] + rx * (u[0] * cos - u[1] * sin),
                    center[1] + ry * (u[0] * sin + u[1] * cos),
                ]
            } else {
                let theta = angle + theta;
                [center[0] + rx * theta.cos(), center[1] + ry * theta.sin()]
            };
            self.points.push([
                LengthPct::Px(point[0] as f32),
                LengthPct::Px(point[1] as f32),
            ]);
            self.curves.push(None);
        }
        Some(())
    }

    fn arc_sampling(
        &self,
        (rx, ry): (f64, f64),
        end: [f64; 2],
        large_arc: bool,
        sweep: bool,
    ) -> Option<ArcSampling> {
        let dx = end[0] - self.current[0];
        let dy = end[1] - self.current[1];
        let diameter = (dx.abs() == 2.0 * rx && dy == 0.0) || (dy.abs() == 2.0 * ry && dx == 0.0);
        let quarter = dx.abs() == rx && dy.abs() == ry;
        Some(if diameter || quarter {
            self.cardinal_arc_sampling(end, diameter, large_arc, sweep)
        } else {
            self.noncardinal_arc_sampling((rx, ry), end, (dx, dy), large_arc, sweep)?
        })
    }

    fn cardinal_arc_sampling(
        &self,
        end: [f64; 2],
        diameter: bool,
        large_arc: bool,
        sweep: bool,
    ) -> ArcSampling {
        let (center, turns, segments) = if diameter {
            (
                [
                    (self.current[0] + end[0]) / 2.0,
                    (self.current[1] + end[1]) / 2.0,
                ],
                2.0,
                112,
            )
        } else {
            let first = [self.current[0], end[1]];
            let cross = (self.current[0] - first[0]) * (end[1] - first[1])
                - (self.current[1] - first[1]) * (end[0] - first[0]);
            let center = if (cross > 0.0) == (sweep != large_arc) {
                first
            } else {
                [end[0], self.current[1]]
            };
            if large_arc {
                (center, 3.0, 168)
            } else {
                (center, 1.0, 56)
            }
        };
        let angle = (self.current[1] - center[1]).atan2(self.current[0] - center[0]);
        (
            center,
            angle,
            if sweep { 1.0 } else { -1.0 } * turns * std::f64::consts::FRAC_PI_2,
            segments,
        )
    }

    fn noncardinal_arc_sampling(
        &self,
        (rx, ry): (f64, f64),
        end: [f64; 2],
        (dx, dy): (f64, f64),
        large_arc: bool,
        sweep: bool,
    ) -> Option<ArcSampling> {
        // Avoid ill-conditioned center conversion near coincident or
        // diametrically opposed endpoints; those need a separate proof.
        let nx = dx / (2.0 * rx);
        let ny = dy / (2.0 * ry);
        let ratio = nx * nx + ny * ny;
        if !(0.01..=0.99).contains(&ratio) {
            return None;
        }
        let sign = if large_arc == sweep { -1.0 } else { 1.0 };
        let coefficient = sign * arc_sqrt((1.0 - ratio) / ratio);
        let center = [
            (self.current[0] + end[0]) * 0.5 - coefficient * rx * dy / (2.0 * ry),
            (self.current[1] + end[1]) * 0.5 + coefficient * ry * dx / (2.0 * rx),
        ];
        let u = [
            (self.current[0] - center[0]) / rx,
            (self.current[1] - center[1]) / ry,
        ];
        let v = [(end[0] - center[0]) / rx, (end[1] - center[1]) / ry];
        let minor = arc_acos((u[0] * v[0] + u[1] * v[1]).clamp(-1.0, 1.0));
        let angle = if large_arc {
            std::f64::consts::TAU - minor
        } else {
            minor
        };
        let angle = if sweep { angle } else { -angle };
        let count = (angle.abs() * 112.0 / std::f64::consts::PI).ceil() as usize + 1;
        if count > 225 {
            // tarpaulin::unreachable: bounded sweep gives at most 225 arc sample segments
            return None;
        }
        // Encode the start unit vector without calling atan2.
        Some((center, f64::NAN, angle, count))
    }

    fn finish(self, zoom: f32, even_odd: bool) -> Option<PolygonSpec> {
        (!self.points.is_empty()).then_some(PolygonSpec {
            points: self.points,
            contour_starts: self.contour_starts,
            curves: self.curves,
            even_odd,
            path_zoom: Some(zoom),
            approximate_arc: self.approximate_arc,
        })
    }
}

fn path_clip_rule(inner: &str) -> Option<(&str, bool)> {
    if inner.len() > 16_384 {
        return None;
    }
    let css_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
    let mut inner = inner.trim_matches(css_space);
    let mut even_odd = false;
    if let Some((rule, rest)) = inner.split_once(',') {
        let rule = rule.trim_matches(css_space);
        if rule.eq_ignore_ascii_case("evenodd") || rule.eq_ignore_ascii_case("nonzero") {
            even_odd = rule.eq_ignore_ascii_case("evenodd");
            inner = rest.trim_matches(css_space);
        }
    }
    Some((inner, even_odd))
}

fn path_clip_spec(inner: &str, zoom: f32) -> Option<PolygonSpec> {
    let (inner, even_odd) = path_clip_rule(inner)?;
    let data = path_clip_data(inner)?;
    let mut state = PathClipState::default();
    for (count, segment) in svgtypes::PathParser::from(data).enumerate() {
        if count >= 512 || state.points.len() >= 256 {
            return None;
        }
        state.push_segment(segment.ok()?, zoom)?;
    }
    state.finish(zoom, even_odd)
}

/// Whether a style contains a CSS path clip requiring native paint evidence.
#[must_use]
pub fn has_path_clip(style: &ComputedStyle) -> bool {
    let css_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
    style
        .get("clip-path")
        .map(|v| v.trim_matches(css_space))
        .is_some_and(|v| {
            v.get(..5)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("path("))
        })
}

/// Whether a style contains a path- or polygon-based clip needing a sidecar.
#[must_use]
pub fn has_vector_clip(style: &ComputedStyle) -> bool {
    let css_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
    has_path_clip(style)
        || style
            .get("clip-path")
            .map(|v| v.trim_matches(css_space))
            .is_some_and(|v| {
                v.get(..8)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case("polygon("))
            })
}

/// Whether a vector clip cannot be represented with native paint evidence.
#[must_use]
pub fn unsupported_vector_clip(style: &ComputedStyle) -> bool {
    has_vector_clip(style) && polygon_spec(style).is_none_or(|spec| spec.has_approximate_arc())
}

/// Whether a path clip cannot be represented with this style's native proof.
#[must_use]
pub fn unsupported_path_clip(style: &ComputedStyle) -> bool {
    has_path_clip(style) && polygon_spec(style).is_none()
}

fn polygon_points(pieces: Vec<&str>, style: &ComputedStyle) -> Option<Vec<[LengthPct; 2]>> {
    let mut points = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let tokens = clip_components(piece)?;
        let [x, y]: [&str; 2] = tokens.try_into().ok()?;
        points.push([
            clip_length(x, font_px(style))?,
            clip_length(y, font_px(style))?,
        ]);
    }
    Some(points)
}

fn polygon_pieces(inner: &str) -> Option<Vec<&str>> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut depth = 0u8;
    for (index, ch) in inner.char_indices() {
        match ch {
            '(' => {
                depth = depth.checked_add(1)?;
                if depth > 64 {
                    return None;
                }
            }
            ')' => {
                depth = depth.checked_sub(1)?;
            }
            ',' if depth == 0 => {
                pieces.push(&inner[start..index]);
                start = index + 1;
                if pieces.len() > 256 {
                    return None;
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    pieces.push(&inner[start..]);
    Some(pieces)
}

/// Parse a bounded HTML polygon or certified linear/Bézier path clip.
/// Missing zoom proof and unsupported grammar return `None`; this does not
/// certify complete CSS clip-path coverage.
#[must_use]
pub fn polygon_spec(style: &ComputedStyle) -> Option<PolygonSpec> {
    if !style.has_html_clip_reference() {
        return None;
    }
    let css_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
    let value = style.get("clip-path")?.trim_matches(css_space);
    if let Some(inner) = value
        .strip_prefix("path(")
        .and_then(|v| v.strip_suffix(')'))
    {
        return path_clip_spec(inner, style.native_clip_zoom()?);
    }
    polygon_value_spec(value, style)
}

fn polygon_fill_rule(pieces: &mut Vec<&str>) -> Option<bool> {
    let css_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
    let first = pieces.first()?.trim_matches(css_space);
    let even_odd = first.eq_ignore_ascii_case("evenodd");
    if even_odd || first.eq_ignore_ascii_case("nonzero") {
        pieces.remove(0);
    }
    if pieces.is_empty() || pieces.len() > 256 {
        return None;
    }
    Some(even_odd)
}

fn polygon_value_spec(value: &str, style: &ComputedStyle) -> Option<PolygonSpec> {
    let inner = value.strip_prefix("polygon(")?.strip_suffix(')')?;
    if inner.len() > 16_384 {
        return None;
    }
    let mut pieces = polygon_pieces(inner)?;
    let even_odd = polygon_fill_rule(&mut pieces)?;
    let points = polygon_points(pieces, style)?;
    let curves = vec![None; points.len()];
    Some(PolygonSpec {
        points,
        contour_starts: vec![0],
        curves,
        even_odd,
        path_zoom: None,
        approximate_arc: false,
    })
}

/// Resolve a bounded HTML `polygon()` clip against its reference box.
#[must_use]
pub fn polygon_clip(
    style: &ComputedStyle,
    width: f32,
    height: f32,
    scale: f32,
) -> Option<PolygonClip> {
    polygon_spec(style)?.resolve(width, height, scale)
}

fn ellipse_geometry(
    position: Option<&[&str]>,
    radii: &[&str],
    circle: bool,
    width: f32,
    height: f32,
    position_value: impl Fn(&str, f32, &str, &str) -> Option<f32>,
    length: impl Fn(&str, f32) -> Option<f32>,
) -> Option<(f32, f32, f32, f32)> {
    let (cx, cy) = match position {
        None => (width / 2.0, height / 2.0),
        Some([x, y]) => (
            position_value(x, width, "left", "right")?,
            position_value(y, height, "top", "bottom")?,
        ),
        _ => return None,
    };
    let x_sides = [cx.abs(), (width - cx).abs()];
    let y_sides = [cy.abs(), (height - cy).abs()];
    let radius = |value: Option<&&str>, basis: f32, sides: &[f32]| -> Option<f32> {
        let value = value.copied().unwrap_or("closest-side");
        let result = if value.eq_ignore_ascii_case("closest-side") {
            sides.iter().copied().fold(f32::INFINITY, f32::min)
        } else if value.eq_ignore_ascii_case("farthest-side") {
            sides.iter().copied().fold(0.0, f32::max)
        } else {
            length(value, basis)?
        };
        (result.is_finite() && result >= 0.0).then_some(result)
    };
    let (rx, ry) = if circle {
        let basis = (width.hypot(height)) / std::f32::consts::SQRT_2;
        let r = radius(
            radii.first(),
            basis,
            &[x_sides[0], x_sides[1], y_sides[0], y_sides[1]],
        )?;
        (r, r)
    } else {
        (
            radius(radii.first(), width, &x_sides)?,
            radius(radii.get(1), height, &y_sides)?,
        )
    };
    Some((cx, cy, rx, ry))
}

fn ellipse_reference_valid(width: f32, height: f32) -> bool {
    width.is_finite() && height.is_finite() && width >= 0.0 && height >= 0.0
}

fn ellipse_parts(style: &ComputedStyle, width: f32, height: f32) -> Option<(Vec<&str>, bool)> {
    let css_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
    let value = style.get("clip-path")?.trim_matches(css_space);
    let (inner, circle) = clip_shape_inner(value, "circle(", "ellipse(")?;
    if inner.len() > 1024 || !ellipse_reference_valid(width, height) {
        return None;
    }
    let parts = clip_components(inner)?;
    if parts.len() > 5 {
        return None;
    }
    Some((parts, circle))
}

// Circle/ellipse subset with one or two absolute/percentage radii and an
// optional two-coordinate position. Other CSS position forms fail closed.
fn ellipse_clip_region(
    style: &ComputedStyle,
    width: f32,
    height: f32,
    scale: f32,
) -> Option<super::fragment::ClipRect> {
    let (parts, circle) = ellipse_parts(style, width, height)?;
    let at = parts.iter().position(|v| v.eq_ignore_ascii_case("at"));
    let radii = &parts[..at.unwrap_or(parts.len())];
    let position = at.map(|index| &parts[index + 1..]);
    if (circle && radii.len() > 1) || (!circle && !radii.is_empty() && radii.len() != 2) {
        return None;
    }
    let length = |value: &str, basis: f32| -> Option<f32> {
        let value = match clip_length(value, font_px(style))? {
            LengthPct::Px(px) => px * scale,
            LengthPct::Pct(pct) => pct * basis / 100.0,
            LengthPct::Calc { pct, px } => pct * basis / 100.0 + px * scale,
            // tarpaulin::unreachable: clip_length emits only Px Pct or Calc lengths
            LengthPct::Auto => return None,
        };
        (value.is_finite() && value.abs() <= 1_000_000.0).then_some(value)
    };
    let position_value = |value: &str, basis: f32, start: &str, end: &str| {
        if value.eq_ignore_ascii_case("center") {
            Some(basis / 2.0)
        } else if value.eq_ignore_ascii_case(start) {
            Some(0.0)
        } else if value.eq_ignore_ascii_case(end) {
            Some(basis)
        } else {
            length(value, basis)
        }
    };
    let (cx, cy, rx, ry) = ellipse_geometry(
        position,
        radii,
        circle,
        width,
        height,
        position_value,
        length,
    )?;
    let (x, y, w, h) = (cx - rx, cy - ry, rx * 2.0, ry * 2.0);
    if ![x, y, w, h].iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(super::fragment::ClipRect {
        x,
        y,
        width: w,
        height: h,
        radii: super::fragment::BorderRadii::from_corners(
            [super::fragment::CornerRadii { h: rx, v: ry }; 4],
        ),
    })
}

/// Whether an absolutely positioned box's `clip: rect()` keeps nothing whatever the
/// box's size: a right edge at or before the left one (an `auto` left is 0), or a bottom
/// edge at or before the top one — the sr-only pattern (`rect(0,0,0,0)`,
/// `rect(1px,1px,1px,1px)`). Static layouts leave such a box out entirely (no box, text or
/// tag; miaskiewicz/turbo-dom#52).
pub(crate) fn clip_keeps_nothing(style: &ComputedStyle) -> bool {
    let Some([top, right, bottom, left]) = clip_offsets(style) else {
        return false;
    };
    let empty = |near: LengthPct, far: LengthPct| match (near, far) {
        (LengthPct::Px(near), LengthPct::Px(far)) => far <= near,
        (LengthPct::Auto, LengthPct::Px(far)) => far <= 0.0,
        _ => false,
    };
    empty(left, right) || empty(top, bottom)
}

/// The CSS `position` scheme (defaults to `static`).
pub fn position_of(s: &ComputedStyle) -> Position {
    match s.get("position").map(str::trim) {
        Some("relative") => Position::Relative,
        Some("absolute") => Position::Absolute,
        Some("fixed") => Position::Fixed,
        Some("sticky") => Position::Sticky,
        _ => Position::Static,
    }
}

/// The CSS `float` of a box (`left`/`right`, else `none`).
pub fn float_of(s: &ComputedStyle) -> Float {
    match s.get("float").map(str::trim) {
        Some("left") => Float::Left,
        Some("right") => Float::Right,
        _ => Float::None,
    }
}

/// The UA sheet's flow-relative padding of the text fields and buttons (Chrome 156's
/// `padding-block` / `padding-inline`, miaskiewicz/turbo-dom#239): `<block> <inline>`
/// in the box's own writing mode, under any `padding` the author sets. It names
/// logical sides, so a vertical layout's relabelling leaves it in place.
pub(crate) const UA_LOGICAL_PADDING: &str = "-internal-ua-padding";

const MARGIN_PROPERTIES: [&str; 8] = [
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "margin-block-start",
    "margin-block-end",
    "margin-inline-start",
    "margin-inline-end",
];

const PADDING_PROPERTIES: [&str; 8] = [
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "padding-block-start",
    "padding-block-end",
    "padding-inline-start",
    "padding-inline-end",
];

/// Split top-level CSS components without separating whitespace inside `calc()`.
pub(crate) fn component_tokens(value: &str) -> Vec<&str> {
    let mut depth = 0_u32;
    let mut start = 0;
    let mut tokens = Vec::new();
    for (index, ch) in value.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if ch.is_ascii_whitespace() && depth == 0 {
            if start < index {
                tokens.push(&value[start..index]);
            }
            start = index + ch.len_utf8();
        }
    }
    if start < value.len() {
        tokens.push(&value[start..]);
    }
    tokens
}

fn edge_tokens<'a>(s: &'a ComputedStyle, prefix: &str) -> [Option<&'a str>; 4] {
    let base = s.get(prefix).or_else(|| {
        (prefix == "padding" && !has_padding_longhand(s))
            .then(|| s.get(UA_LOGICAL_PADDING))
            .flatten()
    });
    let tokens = component_tokens(base.unwrap_or(""));
    let mut edges = match tokens.as_slice() {
        [a] => [Some(*a); 4],
        [a, b] => [Some(*a), Some(*b), Some(*a), Some(*b)],
        [a, b, c] => [Some(*a), Some(*b), Some(*c), Some(*b)],
        [a, b, c, d] => [Some(*a), Some(*b), Some(*c), Some(*d)],
        _ => [None; 4],
    };
    logical_edge_pairs(s, prefix, &mut edges);
    let properties = if prefix == "margin" {
        &MARGIN_PROPERTIES
    } else {
        &PADDING_PROPERTIES
    };
    for (prop, side) in properties.iter().zip([0, 1, 2, 3, 0, 2, 3, 1]) {
        if let Some(value) = s.get(prop) {
            edges[side] = Some(value);
        }
    }
    if prefix == "margin" && quirks_margin_block_end(s) {
        if let Some(value) = s.get(UA_LOGICAL_MARGIN_BLOCK_END) {
            edges[2] = Some(value);
        }
    }
    edges
}

fn logical_edge_pairs<'a>(s: &'a ComputedStyle, prefix: &str, edges: &mut [Option<&'a str>; 4]) {
    let names = if prefix == "margin" {
        ["margin-block", "margin-inline"]
    } else {
        ["padding-block", "padding-inline"]
    };
    for (name, [start, end]) in names.into_iter().zip([[0, 2], [3, 1]]) {
        if let Some(value) = s.get(name) {
            let tokens = component_tokens(value);
            match tokens.as_slice() {
                [one] => {
                    edges[start] = Some(*one);
                    edges[end] = Some(*one);
                }
                [one, two] => {
                    edges[start] = Some(*one);
                    edges[end] = Some(*two);
                }
                _ => {}
            }
        }
    }
}

/// Preserve percentage edges until a layout solver knows their containing block.
pub(crate) fn edge_lengths(s: &ComputedStyle, prefix: &str, fs: f32) -> [LengthPct; 4] {
    edge_tokens(s, prefix).map(|token| {
        token
            .and_then(|value| parse_length_pct(value, fs))
            .unwrap_or(LengthPct::Px(0.0))
    })
}

/// Typed frame declarations from the same font/unit context as box metrics.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TypedEdges {
    pub padding: [LengthPct; 4],
    pub margin: [LengthPct; 4],
    font: u32,
}

impl TypedEdges {
    fn parse(style: &ComputedStyle, font: f32) -> Self {
        Self {
            padding: edge_lengths(style, "padding", font),
            margin: edge_lengths(style, "margin", font),
            font: font.to_bits(),
        }
    }

    pub(crate) fn for_font(self, style: &ComputedStyle, font: f32) -> Self {
        if self.font == font.to_bits() {
            self
        } else {
            Self::parse(style, font)
        }
    }
}

fn resolve_edges(s: &ComputedStyle, prefix: &str, fs: f32, basis: f32) -> Edges {
    resolve_typed_edges(edge_lengths(s, prefix, fs), basis)
}

fn resolve_typed_edges(values: [LengthPct; 4], basis: f32) -> Edges {
    let [top, right, bottom, left] = values.map(|value| value.resolve(basis).unwrap_or(0.0));
    Edges {
        top,
        right,
        bottom,
        left,
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedMetrics {
    pub style: BoxStyle,
    pub edges: TypedEdges,
}

/// Whether the box's block-end margin is the UA quirks.css one (no author block-end
/// margin replaces it).
pub(crate) fn quirks_margin_block_end(s: &ComputedStyle) -> bool {
    s.get(UA_LOGICAL_MARGIN_BLOCK_END).is_some() && !has_block_end_margin(s)
}

/// The UA sheet's quirks-mode form margin (Chrome's quirks.css `margin-block-end: 1em`,
/// miaskiewicz/turbo-dom#282), under any block-end margin the author sets.
pub(crate) const UA_LOGICAL_MARGIN_BLOCK_END: &str = "-internal-ua-margin-block-end";

/// Whether an author block-end margin is set (a `margin` shorthand arrives as
/// longhands): the UA's quirks margin then gives way.
fn has_block_end_margin(s: &ComputedStyle) -> bool {
    s.get("margin-bottom").is_some() || s.get("margin-block-end").is_some()
}

/// Whether a `padding-*` longhand is set (an author `padding` shorthand arrives as
/// longhands): the UA's logical padding then gives way, as a shorthand would.
fn has_padding_longhand(s: &ComputedStyle) -> bool {
    PADDING_PROPERTIES.iter().any(|prop| s.get(prop).is_some())
}

fn length_prop(s: &ComputedStyle, prop: &str, fs: f32, default: LengthPct) -> LengthPct {
    s.get(prop)
        .and_then(|v| parse_length_pct(v, fs))
        .unwrap_or(default)
}

/// One corner's specified `border-*-radius`: its horizontal and vertical radius (a
/// percentage against the border box's width and height respectively).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerRadius {
    pub h: LengthPct,
    pub v: LengthPct,
}

impl CornerRadius {
    /// A square corner.
    pub const ZERO: CornerRadius = CornerRadius {
        h: LengthPct::Px(0.0),
        v: LengthPct::Px(0.0),
    };

    /// The used radii against a `width` x `height` border box (before the overlap
    /// rule); a negative or unresolvable radius is zero.
    #[must_use]
    pub fn resolve(&self, width: f32, height: f32) -> super::fragment::CornerRadii {
        // A huge length (`1e39px`, an infinite `1e400px`) is clamped to Chrome's
        // LayoutUnit max (its computed `3.35544e+07px`), so the overlap rule scales it to
        // the box (a pill) instead of `inf * 0 = NaN`.
        let finite = |r: Option<f32>| r.unwrap_or(0.0).clamp(0.0, LAYOUT_UNIT_MAX);
        super::fragment::CornerRadii {
            h: finite(self.h.resolve(width)),
            v: finite(self.v.resolve(height)),
        }
    }
}

/// Blink's largest `LayoutUnit` in px (`(2^31 - 1) / 64`): a computed `border-radius`
/// never exceeds it (Chrome 156 reads `1e39px` back as `3.35544e+07px`).
const LAYOUT_UNIT_MAX: f32 = 33_554_431.0;

/// The used radii of a `width` x `height` border box with specified corners `spec`
/// (CSS order): percentages resolved per axis, then the overlap rule.
#[must_use]
pub fn resolve_radii(
    spec: &[CornerRadius; 4],
    width: f32,
    height: f32,
) -> super::fragment::BorderRadii {
    super::fragment::BorderRadii::from_corners(spec.map(|c| c.resolve(width, height)))
        .fit(width, height)
}

/// The physical corner longhands in CSS order.
pub(crate) const CORNER_RADIUS_LONGHANDS: [&str; 4] = [
    "border-top-left-radius",
    "border-top-right-radius",
    "border-bottom-right-radius",
    "border-bottom-left-radius",
];

/// The flow-relative corner longhands: `border-{block}-{inline}-radius`.
pub(crate) const LOGICAL_RADIUS_LONGHANDS: [&str; 4] = [
    "border-start-start-radius",
    "border-start-end-radius",
    "border-end-end-radius",
    "border-end-start-radius",
];

/// The physical corner (CSS order) at physical sides `a` and `b` (`top` 0, `right` 1,
/// `bottom` 2, `left` 3; one of them `top` / `bottom`, the other `left` / `right`).
pub(crate) fn corner_at(a: usize, b: usize) -> usize {
    let (edge, side) = if matches!(a, 0 | 2) { (a, b) } else { (b, a) };
    match (edge, side) {
        (0, 3) => 0,
        (0, _) => 1,
        (_, 1) => 2,
        _ => 3,
    }
}

/// For each flow-relative corner ([`LOGICAL_RADIUS_LONGHANDS`] order), the physical
/// corner it names in a box of `style`'s writing mode and direction (CSS Logical 1 §4.5).
fn logical_corners(style: &ComputedStyle) -> [usize; 4] {
    use super::writing::WritingMode;
    let mode = WritingMode::of(style);
    let rtl = style.get("direction").map(str::trim) == Some("rtl");
    let block_start = match mode {
        WritingMode::HorizontalTb => 0,
        WritingMode::VerticalRl => 1,
        WritingMode::VerticalLr | WritingMode::SidewaysLr => 3,
    };
    let inline_start = match (mode.vertical(), rtl != (mode == WritingMode::SidewaysLr)) {
        (false, false) => 3,
        (false, true) => 1,
        (true, false) => 0,
        (true, true) => 2,
    };
    let (block_end, inline_end) = ((block_start + 2) % 4, (inline_start + 2) % 4);
    [
        corner_at(block_start, inline_start),
        corner_at(block_start, inline_end),
        corner_at(block_end, inline_end),
        corner_at(block_end, inline_start),
    ]
}

/// Each physical corner's specified radius text (CSS order): a flow-relative longhand
/// mapped through `style`'s writing mode and direction, else the physical longhand,
/// else the `border-radius` shorthand's part (flow-relative longhands win as they do for
/// the side properties). `None`: the initial `0`.
pub(crate) fn corner_radius_values(style: &ComputedStyle) -> [Option<String>; 4] {
    let shorthand = style
        .get("border-radius")
        .and_then(|v| turbo_dom::rtdom::css_shorthand::expand("border-radius", v))
        .unwrap_or_default();
    let mut out: [Option<String>; 4] = std::array::from_fn(|i| {
        style
            .get(CORNER_RADIUS_LONGHANDS[i])
            .map(str::to_string)
            .or_else(|| {
                shorthand
                    .iter()
                    .find(|l| l.name == CORNER_RADIUS_LONGHANDS[i])
                    .map(|l| l.value.clone())
            })
    });
    for (name, corner) in LOGICAL_RADIUS_LONGHANDS.iter().zip(logical_corners(style)) {
        if let Some(v) = style.get(name) {
            out[corner] = Some(v.to_string());
        }
    }
    out
}

/// One `border-*-radius` longhand value, `<h> [<v>]` (an invalid or negative value is
/// the initial square corner).
fn corner_radius(value: &str, fs: f32) -> CornerRadius {
    let parts: Vec<LengthPct> = css_value_tokens(value)
        .iter()
        .map(|t| parse_length_pct(t, fs).filter(|l| *l != LengthPct::Auto))
        .collect::<Option<_>>()
        .unwrap_or_default();
    match parts.as_slice() {
        [r] => CornerRadius { h: *r, v: *r },
        [h, v] => CornerRadius { h: *h, v: *v },
        _ => CornerRadius::ZERO,
    }
}

/// The four corners' `border-*-radius` (CSS order; miaskiewicz/turbo-dom#253).
fn border_radius_of(s: &ComputedStyle, fs: f32) -> [CornerRadius; 4] {
    corner_radius_values(s).map(|v| v.map_or(CornerRadius::ZERO, |v| corner_radius(&v, fs)))
}

fn border_width_token(token: &str, fs: f32) -> Option<u16> {
    let w = match token {
        "thin" => 1.0,
        "medium" => 3.0,
        "thick" => 5.0,
        "none" => 0.0,
        other => parse_px(other, fs)?,
    };
    Some(w.round().clamp(0.0, f32::from(u16::MAX)) as u16)
}

/// A side's declared border colour: `currentcolor` (explicit, or the initial value a
/// shorthand without a colour sets) or a parsed colour (miaskiewicz/turbo-dom#303).
#[derive(Clone, Copy, Debug, PartialEq)]
enum SideColour {
    Current,
    Rgba(Rgba),
}

/// A border colour token: `currentcolor` (any case), else a parsed colour.
fn border_colour_token(token: &str) -> Option<SideColour> {
    if token.trim().eq_ignore_ascii_case("currentcolor") {
        Some(SideColour::Current)
    } else {
        parse_color(token).map(SideColour::Rgba)
    }
}

/// One side's width and declared colour (`None`: nothing declared one).
type DeclaredSide = (u16, Option<SideColour>);

/// One side from a `border` / `border-<name>` shorthand; the colour it omits is its
/// initial `currentcolor`.
fn parse_border_shorthand(v: Option<&str>, fs: f32) -> DeclaredSide {
    let Some(text) = v else { return (0, None) };
    let mut side = (0, Some(SideColour::Current));
    for token in css_value_tokens(text) {
        if let Some(w) = border_width_token(token, fs) {
            side.0 = w;
        } else if let Some(c) = border_colour_token(token) {
            side.1 = Some(c);
        }
    }
    side
}

#[derive(Clone, Copy)]
struct BorderProperties {
    shorthand: &'static str,
    width: &'static str,
    color: &'static str,
    style: &'static str,
}

const BORDER_PROPERTIES: [BorderProperties; 4] = [
    BorderProperties {
        shorthand: "border-top",
        width: "border-top-width",
        color: "border-top-color",
        style: "border-top-style",
    },
    BorderProperties {
        shorthand: "border-right",
        width: "border-right-width",
        color: "border-right-color",
        style: "border-right-style",
    },
    BorderProperties {
        shorthand: "border-bottom",
        width: "border-bottom-width",
        color: "border-bottom-color",
        style: "border-bottom-style",
    },
    BorderProperties {
        shorthand: "border-left",
        width: "border-left-width",
        color: "border-left-color",
        style: "border-left-style",
    },
];

/// Side `name`'s width and colour, `currentcolor` resolved to the box's `color`; an
/// `inset` / `outset` side's `currentcolor` paints Chrome 156's fixed #eeeeee light /
/// #9a9a9a dark pair instead (measured: `currentcolor-outset` / `-inset-explicit`).
/// An inset border's physical top and left (an outset one's bottom and right) are its
/// dark sides (miaskiewicz/turbo-dom#257); `name` is a side of the box's writing-mode
/// space, `top_or_left` whether it is a physical top or left side.
fn resolve_border_side(
    s: &ComputedStyle,
    props: BorderProperties,
    fs: f32,
    top_or_left: bool,
) -> BorderSide {
    // Base: the `border` shorthand, overridden by the per-side `border-<name>`.
    let mut b = parse_border_shorthand(s.get("border"), fs);
    if let Some(v) = s.get(props.shorthand) {
        b = parse_border_shorthand(Some(v), fs);
    }
    apply_border_longhands(&mut b, s, props, fs);
    let inset = match border_side_style(s, props) {
        Some("inset") => Some(true),
        Some("outset") => Some(false),
        _ => None,
    };
    // A painted side no declaration coloured (`border-width` + `border-style` only)
    // keeps the initial `currentcolor`.
    let declared = b.1.or((b.0 > 0).then_some(SideColour::Current));
    let color = match (declared, inset) {
        (None, _) => None,
        (Some(SideColour::Current), None) => Some(colour_of(s)),
        (Some(SideColour::Current), Some(inset)) => Some(if top_or_left == inset {
            Rgba::new(0x9a, 0x9a, 0x9a, 255)
        } else {
            Rgba::new(0xee, 0xee, 0xee, 255)
        }),
        (Some(SideColour::Rgba(c)), None) => Some(c),
        (Some(SideColour::Rgba(c)), Some(inset)) => {
            Some(border_style_colour(c, top_or_left == inset))
        }
    };
    BorderSide { width: b.0, color }
}

/// Apply the `border-{color,width}` and `border-<name>-{width,color}` longhands over
/// a side already parsed from the shorthands. Without this a
/// `border:1px solid transparent` + `border-color:#72777d` (Codex's radio icon) kept
/// the transparent colour and the circle outline was invisible.
fn apply_border_longhands(
    b: &mut DeclaredSide,
    s: &ComputedStyle,
    props: BorderProperties,
    fs: f32,
) {
    if let Some(c) = s.get("border-color").and_then(border_colour_token) {
        b.1 = Some(c);
    }
    if let Some(w) = s
        .get("border-width")
        .and_then(|v| border_width_token(v, fs))
    {
        b.0 = w;
    }
    if let Some(w) = s.get(props.width).and_then(|v| border_width_token(v, fs)) {
        b.0 = w;
    }
    if let Some(c) = s.get(props.color).and_then(border_colour_token) {
        b.1 = Some(c);
    }
}

fn resolve_borders(s: &ComputedStyle, fs: f32) -> BorderEdges {
    let mode = super::writing::WritingMode::of(s);
    let side = |i: usize| resolve_border_side(s, BORDER_PROPERTIES[i], fs, mode.top_or_left(i));
    BorderEdges {
        top: side(0),
        right: side(1),
        bottom: side(2),
        left: side(3),
    }
}

/// The `border-style` keyword of side `name`: the `border-<name>-style` longhand's, else
/// `border-<name>`'s, else the `border` shorthand's.
fn border_side_style<'a>(s: &'a ComputedStyle, props: BorderProperties) -> Option<&'a str> {
    let keyword = |v: &'a str| v.split_whitespace().find(|t| BORDER_STYLES.contains(t));
    s.get(props.style)
        .map(str::trim)
        .or_else(|| s.get(props.shorthand).and_then(keyword))
        .or_else(|| s.get("border").and_then(keyword))
}

const BORDER_STYLES: [&str; 10] = [
    "none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset",
];

/// The dark (`dark`) or light side's colour of an inset / outset border of colour `c`
/// (Blink's `CalculateBorderStyleColor`): the colour darkened and lightened; a colour too
/// dark to darken (it darkens to black) is lightened once for the dark sides and twice
/// for the light ones.
#[must_use]
pub fn border_style_colour(c: Rgba, dark: bool) -> Rgba {
    let darkened = scale_colour(c, |v| (v - 0.33).max(0.0) / v);
    let too_dark = (darkened.r, darkened.g, darkened.b) == (0, 0, 0);
    match (too_dark, dark) {
        (false, true) => darkened,
        (false, false) | (true, true) => lighten(c),
        (true, false) => lighten(lighten(c)),
    }
}

/// Blink's `Color::Light()`: the brightest channel gains a third, the others in
/// proportion; black becomes `#545454`.
fn lighten(c: Rgba) -> Rgba {
    if (c.r, c.g, c.b) == (0, 0, 0) {
        return Rgba {
            r: 0x54,
            g: 0x54,
            b: 0x54,
            a: c.a,
        };
    }
    scale_colour(c, |v| (v + 0.33).min(1.0) / v)
}

/// `c` with every channel times `multiplier(v)` (`v` its brightest channel in 0..=1),
/// truncated like Blink's `nextafterf(256, 0)` scale; black stays black.
fn scale_colour(c: Rgba, multiplier: impl Fn(f32) -> f32) -> Rgba {
    let v = f32::from(c.r.max(c.g).max(c.b)) / 255.0;
    let m = if v == 0.0 { 0.0 } else { multiplier(v) };
    let channel = |x: u8| (f32::from(x) / 255.0 * m * 255.999_98) as u8;
    Rgba {
        r: channel(c.r),
        g: channel(c.g),
        b: channel(c.b),
        a: c.a,
    }
}

/// The `font-family` list; with no declaration anywhere up the tree, the initial value
/// `serif` (Chrome's default font: Times on macOS; miaskiewicz/turbo-dom#319), not the
/// registry's first face.
fn font_families(s: &ComputedStyle) -> Vec<String> {
    s.get("font-family").map_or_else(
        || vec!["serif".to_owned()],
        |v| {
            v.split(',')
                .map(|f| f.trim().trim_matches(['"', '\'']).to_string())
                .filter(|f| !f.is_empty())
                .collect()
        },
    )
}

fn font_weight(s: &ComputedStyle) -> u16 {
    match s.get("font-weight").unwrap_or("normal").trim() {
        "normal" => 400,
        "bold" => 700,
        n => n.parse().unwrap_or(400),
    }
}

fn font_italic(s: &ComputedStyle) -> bool {
    matches!(
        s.get("font-style").map(str::trim),
        Some("italic" | "oblique")
    )
}

fn letter_spacing(s: &ComputedStyle, fs: f32) -> f32 {
    s.get("letter-spacing")
        .and_then(|v| parse_px(v, fs))
        .unwrap_or(0.0)
}

fn line_height(s: &ComputedStyle, fs: f32) -> Option<f32> {
    let v = s.get("line-height")?.trim();
    if v.eq_ignore_ascii_case("normal") {
        return None;
    }
    match v.parse::<f32>() {
        Ok(mult) => Some(mult * fs),
        Err(_) => parse_px(v, fs),
    }
}

fn align_of(s: &ComputedStyle) -> crate::text::Align {
    align_in(s, s.get("direction").map(str::trim) == Some("rtl"))
}

/// `text-align` of `s` in a paragraph of direction `rtl` (a `unicode-bidi: plaintext`
/// paragraph's own, miaskiewicz/turbo-dom#238).
pub(crate) fn align_in(s: &ComputedStyle, rtl: bool) -> crate::text::Align {
    use crate::text::Align;
    let value = s.get("text-align").unwrap_or("start").trim();
    match value.strip_prefix("-webkit-").unwrap_or(value) {
        "right" => Align::Right,
        "center" => Align::Center,
        "justify" => Align::Justify,
        // The logical keywords follow `direction` (miaskiewicz/turbo-dom#190).
        "start" if rtl => Align::Right,
        "end" if !rtl => Align::Right,
        _ => Align::Left,
    }
}

/// Whether `text-align` is a legacy `-webkit-*` value (see [`BoxStyle::legacy_align`]).
fn legacy_align_of(s: &ComputedStyle) -> bool {
    s.get("text-align")
        .is_some_and(|value| value.trim().starts_with("-webkit-"))
}

fn white_space_of(s: &ComputedStyle) -> crate::text::WhiteSpace {
    use crate::text::WhiteSpace;
    match s.get("white-space").unwrap_or("normal").trim() {
        "pre" => WhiteSpace::Pre,
        "nowrap" => WhiteSpace::NoWrap,
        _ => WhiteSpace::Normal,
    }
}

fn vertical_align_of(s: &ComputedStyle) -> VAlign {
    match s.get("vertical-align").unwrap_or("baseline").trim() {
        "sub" => VAlign::Sub,
        "super" => VAlign::Super,
        "middle" => VAlign::Middle,
        "top" => VAlign::Top,
        "bottom" => VAlign::Bottom,
        _ => VAlign::Baseline,
    }
}

/// A `break-before` / `break-after` value, falling back to its legacy
/// `page-break-*` alias when the standard property is unset (CSS Fragmentation 3
/// §3.4). Chrome 156 forces a page break for `page`, `left`, `right`, `recto`
/// and `verso` (no blank page for the side values), a column break for `column`,
/// and page breaks for the legacy `always` / `left` / `right`; the Fragmentation
/// 4 `always` is not supported (miaskiewicz/turbo-dom#204). Column and page
/// classes stay distinct so the paginator (turbo-html2pdf) and the multicol
/// flow each honor their own (turbo-html2pdf#69 — the paginator must not treat
/// `break-{before,after}: column` as a page break). Keywords are ASCII
/// case-insensitive. `region` / `avoid-region` stay rejected (not implemented).
#[must_use]
pub fn break_rule_of(s: &ComputedStyle, prop: &str) -> BreakRule {
    if let Some(v) = s.get(prop) {
        return match v.trim().to_ascii_lowercase().as_str() {
            "avoid" => BreakRule::Avoid,
            "avoid-page" => BreakRule::AvoidPage,
            "avoid-column" => BreakRule::AvoidColumn,
            "page" | "left" | "right" | "recto" | "verso" => BreakRule::Page,
            "column" => BreakRule::Column,
            _ => BreakRule::Auto,
        };
    }
    let legacy = s.get(&format!("page-{prop}")).unwrap_or("auto");
    match legacy.trim().to_ascii_lowercase().as_str() {
        "avoid" => BreakRule::Avoid,
        "always" | "left" | "right" => BreakRule::Page,
        _ => BreakRule::Auto,
    }
}

/// CSS `opacity` as a `0..=1` alpha: a number or a percentage, clamped; `1` when
/// absent or unparsable.
fn opacity_of(s: &ComputedStyle) -> f32 {
    let Some(v) = s.get("opacity").map(str::trim) else {
        return 1.0;
    };
    let parsed = match v.strip_suffix('%') {
        Some(pct) => pct.trim().parse::<f32>().map(|p| p / 100.0),
        None => v.parse::<f32>(),
    };
    parsed
        .ok()
        .filter(|o| !o.is_nan())
        .map_or(1.0, |o| o.clamp(0.0, 1.0))
}

/// `break-inside: avoid | avoid-page`, or the legacy `page-break-inside: avoid`.
#[must_use]
pub fn break_inside_avoid_of(s: &ComputedStyle) -> bool {
    let is = |prop: &str, want: &[&str]| {
        s.get(prop)
            .is_some_and(|v| want.contains(&v.trim().to_ascii_lowercase().as_str()))
    };
    is("break-inside", &["avoid", "avoid-page"]) || is("page-break-inside", &["avoid"])
}

/// Review R4 M2 (#473): `break-inside: avoid | avoid-column` reads through the
/// shared [`break_rule_of`] parser now that `avoid` and `avoid-page` map to
/// distinct variants ([`BreakRule::Avoid`] vs [`BreakRule::AvoidPage`]); the
/// prior sibling parser (`break_inside_column_avoid_of`) is gone, so the
/// "which keywords forbid a column break here" set lives in exactly one
/// place — the `break_rule_of` match. CSS Fragmentation 3 §4.1: `avoid`
/// suppresses every break (page + column + region), `avoid-column` only
/// column, `avoid-page` only page (NOT a column-break-avoid).
#[must_use]
pub fn break_inside_column_avoid_of(s: &ComputedStyle) -> bool {
    matches!(
        break_rule_of(s, "break-inside"),
        BreakRule::Avoid | BreakRule::AvoidColumn,
    )
}

/// A positive-integer property (`orphans` / `widows`): `0`, negatives and non-integers
/// are invalid (`default`), and values past `u8::MAX` saturate rather than reset.
fn int_prop(s: &ComputedStyle, prop: &str, default: u8) -> u8 {
    s.get(prop)
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
        .map_or(default, |n| u8::try_from(n).unwrap_or(u8::MAX))
}

/// The box's `color` (the initial black when absent or unparsed): what `currentcolor`
/// resolves to.
fn colour_of(s: &ComputedStyle) -> Rgba {
    s.get("color").and_then(parse_color).unwrap_or(Rgba::BLACK)
}

fn resolve_box_metrics(s: &ComputedStyle, fs: f32, ctx: ResolveCtx, edges: TypedEdges) -> BoxStyle {
    BoxStyle {
        display: display_of(s),
        position: position_of(s),
        float: float_of(s),
        inset_top: length_prop(s, "top", fs, LengthPct::Auto),
        inset_right: length_prop(s, "right", fs, LengthPct::Auto),
        inset_bottom: length_prop(s, "bottom", fs, LengthPct::Auto),
        inset_left: length_prop(s, "left", fs, LengthPct::Auto),
        z_index: s.get("z-index").and_then(|v| v.trim().parse::<i32>().ok()),
        margin: resolve_typed_edges(edges.margin, ctx.cb_width),
        padding: resolve_typed_edges(edges.padding, ctx.cb_width),
        border: resolve_borders(s, fs),
        width: length_prop(s, "width", fs, LengthPct::Auto),
        height: length_prop(s, "height", fs, LengthPct::Auto),
        min_width: length_prop(s, "min-width", fs, LengthPct::Px(0.0)),
        max_width: length_prop(s, "max-width", fs, LengthPct::Auto),
        min_height: length_prop(s, "min-height", fs, LengthPct::Px(0.0)),
        max_height: length_prop(s, "max-height", fs, LengthPct::Auto),
        aspect_ratio: s.get("aspect-ratio").and_then(parse_aspect_ratio),
        border_radius: border_radius_of(s, fs),
        box_sizing: box_sizing_of(s),
        font_families: font_families(s),
        font_size: fs,
        font_weight: font_weight(s),
        italic: font_italic(s),
        color: colour_of(s),
        line_height: line_height(s, fs),
        text_align: align_of(s),
        legacy_align: legacy_align_of(s),
        rtl: s.get("direction").map(str::trim) == Some("rtl"),
        white_space: white_space_of(s),
        letter_spacing: letter_spacing(s, fs),
        vertical_align: vertical_align_of(s),
        break_before: break_rule_of(s, "break-before"),
        break_after: break_rule_of(s, "break-after"),
        break_inside_avoid: break_inside_avoid_of(s),
        orphans: int_prop(s, "orphans", 2),
        widows: int_prop(s, "widows", 2),
        background: background_of(s),
        box_shadow: box_shadow_of(s, fs),
        background_gradient: linear_gradient_of(s, fs),
        transform: transform_of(s, fs),
        transform_origin: transform_origin_of(s, fs),
        opacity: opacity_of(s),
    }
}

/// Parse `transform-origin` into `(x, y)` `<length-percentage>` offsets from the
/// box's top-left. Keywords map to percentages (`left`/`top`=0, `center`=50,
/// `right`/`bottom`=100); horizontal keywords bind to x and vertical ones to y (so
/// `top left` and `left top` are equivalent), while `center`/lengths fill the
/// remaining axes positionally (x then y). A third (z) token is ignored. Missing
/// axes default to `50%`. Origin: fixture `transform-scale-origin` — `top left`
/// was silently falling back to the box centre.
fn transform_origin_of(s: &ComputedStyle, fs: f32) -> (LengthPct, LengthPct) {
    let default = (LengthPct::Pct(50.0), LengthPct::Pct(50.0));
    let Some(v) = s.get("transform-origin") else {
        return default;
    };
    let (mut x, mut y) = (None, None);
    let mut positional: Vec<LengthPct> = Vec::new();
    for tok in v.split_whitespace().take(3) {
        match tok.to_ascii_lowercase().as_str() {
            "left" => x = Some(LengthPct::Pct(0.0)),
            "right" => x = Some(LengthPct::Pct(100.0)),
            "top" => y = Some(LengthPct::Pct(0.0)),
            "bottom" => y = Some(LengthPct::Pct(100.0)),
            "center" => positional.push(LengthPct::Pct(50.0)),
            other => {
                if let Some(lp) = parse_length_pct(other, fs) {
                    positional.push(lp);
                }
            }
        }
    }
    let mut pos = positional.into_iter();
    let x = x.or_else(|| pos.next()).unwrap_or(LengthPct::Pct(50.0));
    let y = y.or_else(|| pos.next()).unwrap_or(LengthPct::Pct(50.0));
    (x, y)
}

fn normalized_transform(value: &str) -> std::borrow::Cow<'_, str> {
    if value.bytes().any(|byte| byte.is_ascii_uppercase()) {
        value.to_ascii_lowercase().into()
    } else {
        value.into()
    }
}

/// Parse a CSS 2D `transform` list into a [`RawTransform`]: the non-translate
/// functions (`scale`/`rotate`/`matrix`/`skew`) multiply into the linear part, and
/// a leading `translate*` keeps its `<length-percentage>` offsets for layout to
/// resolve against the box size. `None` for `none`/absent/no recognized function.
/// (Exact when the translate leads the list — the dominant real-world form,
/// `translate(...) scale(...)`; a translate BEHIND a rotate is approximated.)
fn transform_of(s: &ComputedStyle, fs: f32) -> Option<RawTransform> {
    let value = normalized_transform(s.get("transform")?.trim());
    if is_none_keyword(&value) {
        return None;
    }
    if value.contains("matrix3d(") {
        if let Some(exact) = affine::raw_embedded_matrix_list(&value, fs) {
            return Some(exact);
        }
        // Preserve the older recognized pieces for unsupported static profiles.
        // Safe planar trees use the size-aware exact native evaluator at paint.
    }
    let mut acc = TransformAcc {
        linear: [1.0, 0.0, 0.0, 1.0], // identity 2×2 as (a,b,c,d)
        tx: LengthPct::Px(0.0),
        ty: LengthPct::Px(0.0),
    };
    let mut any = false;
    for (name, args) in transform_functions(&value) {
        any |= apply_transform_fn(&mut acc, &name, &args, fs);
    }
    any.then_some(RawTransform {
        linear: acc.linear,
        tx: acc.tx,
        ty: acc.ty,
    })
}

/// Accumulated 2D-transform state built by folding over the function list: the
/// 2×2 linear part (as `(a, b, c, d)`) and the pending translate offsets.
struct TransformAcc {
    linear: [f32; 4],
    tx: LengthPct,
    ty: LengthPct,
}

/// Apply one parsed transform function to `acc`, returning whether it was a
/// recognized function (so the caller knows the list contributed anything).
/// Unrecognized functions (`perspective`, non-planar `matrix3d`, …) are
/// ignored and return `false`.
fn apply_transform_fn(acc: &mut TransformAcc, name: &str, args: &[&str], fs: f32) -> bool {
    let n = |i: usize| {
        args.get(i).and_then(|a| {
            a.trim()
                .parse::<f32>()
                .ok()
                .or_else(|| parse_calculated_number(a).map(|value| value as f32))
        })
    };
    match name {
        "translatex" => acc.tx = len_or_zero(args.first(), fs),
        "translatey" => acc.ty = len_or_zero(args.first(), fs),
        "translate" | "translate3d" => {
            acc.tx = len_or_zero(args.first(), fs);
            acc.ty = len_or_zero(args.get(1), fs);
        }
        "scale" | "scale3d" => {
            let sx = n(0).unwrap_or(1.0);
            let sy = n(1).unwrap_or(sx);
            acc.linear = mul_linear(acc.linear, [sx, 0.0, 0.0, sy]);
        }
        "scalex" => acc.linear = mul_linear(acc.linear, [n(0).unwrap_or(1.0), 0.0, 0.0, 1.0]),
        "scaley" => acc.linear = mul_linear(acc.linear, [1.0, 0.0, 0.0, n(0).unwrap_or(1.0)]),
        "rotate" | "rotatez" => {
            let (sn, c) = parse_angle(args.first())
                .unwrap_or(0.0)
                .to_radians()
                .sin_cos();
            acc.linear = mul_linear(acc.linear, [c, sn, -sn, c]);
        }
        // Admit only the z-axis 2D-equivalent form: x = y = 0, finite z != 0.
        // The sign of z flips the rotation direction. Other axes carry real
        // depth and are not folded into the 2D linear part.
        "rotate3d" if args.len() == 4 => {
            if let (Some(x), Some(y), Some(z), Some(angle)) =
                (n(0), n(1), n(2), parse_angle(args.get(3)))
            {
                if x == 0.0 && y == 0.0 && z != 0.0 && z.is_finite() {
                    let (sn, c) = angle.to_radians().sin_cos();
                    let signed = z.signum() * sn;
                    acc.linear = mul_linear(acc.linear, [c, signed, -signed, c]);
                }
            }
        }
        "skew" => {
            let x = parse_angle(args.first()).unwrap_or(0.0).to_radians().tan();
            let y = parse_angle(args.get(1)).unwrap_or(0.0).to_radians().tan();
            acc.linear = mul_linear(acc.linear, [1.0, y, x, 1.0]);
        }
        "skewx" => {
            let t = parse_angle(args.first()).unwrap_or(0.0).to_radians().tan();
            acc.linear = mul_linear(acc.linear, [1.0, 0.0, t, 1.0]);
        }
        "skewy" => {
            let t = parse_angle(args.first()).unwrap_or(0.0).to_radians().tan();
            acc.linear = mul_linear(acc.linear, [1.0, t, 0.0, 1.0]);
        }
        "matrix" if args.len() == 6 => {
            let m: Vec<f32> = (0..args.len()).filter_map(n).collect();
            if m.len() == 6 {
                acc.linear = mul_linear(acc.linear, [m[0], m[1], m[2], m[3]]);
                acc.tx = LengthPct::Px(m[4]);
                acc.ty = LengthPct::Px(m[5]);
            }
        }
        _ => return false,
    }
    true
}

/// A CSS keyword value that produces no effect: empty or the `none` keyword.
fn is_none_keyword(value: &str) -> bool {
    value.is_empty() || value.eq_ignore_ascii_case("none")
}

/// Multiply two 2×2 linear parts stored as `(a, b, c, d)` = `[[a, c], [b, d]]`
/// (CSS `matrix` order): the result applies `l1` after `l2` (`l1 · l2`).
fn mul_linear(l1: [f32; 4], l2: [f32; 4]) -> [f32; 4] {
    let [a1, b1, c1, d1] = l1;
    let [a2, b2, c2, d2] = l2;
    [
        a1 * a2 + c1 * b2,
        b1 * a2 + d1 * b2,
        a1 * c2 + c1 * d2,
        b1 * c2 + d1 * d2,
    ]
}

/// A `<length-percentage>` transform arg → `LengthPct` (px resolved via `fs`),
/// defaulting to `0` for an absent/`0`/unparsable arg.
fn len_or_zero(tok: Option<&&str>, fs: f32) -> LengthPct {
    match tok.map(|t| t.trim()) {
        Some(t) if !t.is_empty() && t != "0" => {
            parse_length_pct(t, fs).unwrap_or(LengthPct::Px(0.0))
        }
        _ => LengthPct::Px(0.0),
    }
}

/// A calculated dimensionless CSS number.
pub(crate) fn parse_calculated_number(value: &str) -> Option<f64> {
    calc::number(value)
}

/// A calculated CSS angle in degrees.
pub(crate) fn parse_calculated_angle(value: &str) -> Option<f64> {
    calc::angle(value)
}

/// Strip an ASCII-case-insensitive unit without changing the numeric prefix.
pub(crate) fn strip_ascii_case_suffix<'a>(value: &'a str, suffix: &str) -> Option<&'a str> {
    let split = value.len().checked_sub(suffix.len())?;
    value
        .get(split..)?
        .eq_ignore_ascii_case(suffix)
        .then(|| &value[..split])
}

/// A CSS `<angle>` → degrees (`deg`/`rad`/`grad`/`turn`, bare number = deg).
fn parse_angle(tok: Option<&&str>) -> Option<f32> {
    let t = tok?.trim();
    if t.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("calc(")) {
        return parse_calculated_angle(t).map(|angle| angle.rem_euclid(360.0) as f32);
    }
    for (unit, factor) in [("deg", 1.0), ("grad", 0.9), ("turn", 360.0)] {
        if let Some(num) = strip_ascii_case_suffix(t, unit) {
            return num.trim().parse::<f32>().ok().map(|v| v * factor);
        }
    }
    if let Some(num) = strip_ascii_case_suffix(t, "rad") {
        return num.trim().parse::<f32>().ok().map(f32::to_degrees);
    }
    t.parse::<f32>().ok() // bare number = degrees
}

/// Split a `transform` value into `(lowercased-function-name, args)` pairs.
fn transform_functions(value: &str) -> Vec<(String, Vec<&str>)> {
    let mut out = Vec::new();
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        i = skip_separators(bytes, i);
        // function name = run up to '('
        let name_start = i;
        i = scan_until(bytes, i, b'(');
        if i >= bytes.len() {
            break;
        }
        let name = value[name_start..i].trim().to_ascii_lowercase();
        i += 1; // past '('
        let args_start = i;
        let mut depth = 0usize;
        while i < bytes.len() {
            match bytes[i] {
                b'(' => depth += 1,
                b')' if depth == 0 => break,
                b')' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        let args: Vec<&str> = value[args_start..i.min(bytes.len())]
            .split(',')
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .collect();
        if !name.is_empty() {
            out.push((name, args));
        }
        i += 1; // past ')'
    }
    out
}

/// Advance past any run of ASCII whitespace and commas, returning the new index.
fn skip_separators(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
        i += 1;
    }
    i
}

/// Advance until `bytes[i] == stop` (or the end), returning that index.
fn scan_until(bytes: &[u8], mut i: usize, stop: u8) -> usize {
    while i < bytes.len() && bytes[i] != stop {
        i += 1;
    }
    i
}

/// A specified `linear-gradient(...)` (miaskiewicz/turbo-dom#264): its direction, its
/// colour stops with their positions as written (a length, a percentage of the gradient
/// line, or none), and whether it repeats. [`GradientSpec::resolve`] places the stops on
/// the gradient line of the box or tile it paints.
#[derive(Debug, Clone, PartialEq)]
pub struct GradientSpec {
    pub angle_deg: f32,
    pub stops: Vec<StopSpec>,
    /// `repeating-linear-gradient(...)`: the stops repeat along the line, every
    /// distance from the first stop to the last.
    pub repeating: bool,
}

/// One specified colour stop: its colour and its position, if it has one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StopSpec {
    pub color: Rgba,
    pub pos: Option<LengthPct>,
}

/// The most stops a repeating gradient unrolls to; a finer one paints its average
/// colour, as its repeats are far below a pixel.
const MAX_REPEATED_STOPS: usize = 4096;

impl GradientSpec {
    /// The gradient as painted over a `width x height` box: CSS Images 3's colour stop
    /// fixup on the gradient line (`|w sin a| + |h cos a|` long) — a missing first / last
    /// position is the line's start / end, a position before an earlier one moves up to
    /// it, missing ones spread evenly — then a repeating gradient unrolled over the line,
    /// and the stops cut to `0..=1` (the painters pad past them). `None` for a line of no
    /// length.
    #[must_use]
    pub fn resolve(&self, width: f32, height: f32) -> Option<super::fragment::LinearGradient> {
        let theta = self.angle_deg.to_radians();
        let line = width * theta.sin().abs() + height * theta.cos().abs();
        if !(line > 0.0 && line.is_finite()) || self.stops.len() < 2 {
            return None;
        }
        let n = self.stops.len();
        let mut positions: Vec<Option<f32>> = self
            .stops
            .iter()
            .map(|stop| stop.pos.and_then(|p| p.resolve(line)).map(|px| px / line))
            .collect();
        for (i, slot) in positions.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = endpoint_default(i, n);
            }
        }
        let mut highest = f32::NEG_INFINITY;
        for slot in positions.iter_mut().flatten() {
            highest = highest.max(*slot);
            *slot = highest;
        }
        fill_position_gaps(&mut positions);
        let stops: Vec<(f32, Rgba)> = positions
            .into_iter()
            .map(|p| p.unwrap_or(0.0))
            .zip(self.stops.iter().map(|s| s.color))
            .collect();
        let stops = if self.repeating {
            repeated(&stops)
        } else {
            stops
        };
        Some(super::fragment::LinearGradient {
            angle_deg: self.angle_deg,
            stops: cut_to_line(&stops)
                .into_iter()
                .map(|(pos, color)| super::fragment::GradientStop { color, pos })
                .collect(),
        })
    }
}

/// A repeating gradient's stops copied every period (first to last stop) across the
/// whole `0..=1` line; a zero period, or one too fine to unroll, is its average colour.
fn repeated(stops: &[(f32, Rgba)]) -> Vec<(f32, Rgba)> {
    let (first, last) = (stops[0].0, stops[stops.len() - 1].0);
    let period = last - first;
    let from = ((0.0 - first) / period).floor();
    let to = ((1.0 - first) / period).ceil();
    let copies = to - from;
    if !(period > 0.0 && copies * stops.len() as f32 <= MAX_REPEATED_STOPS as f32) {
        let color = average(stops);
        return vec![(0.0, color), (1.0, color)];
    }
    let mut out = Vec::new();
    let mut k = from;
    while k < to {
        out.extend(stops.iter().map(|&(pos, color)| (pos + k * period, color)));
        k += 1.0;
    }
    out
}

/// The colour a gradient averages to over its stops' span (each segment weighted by its
/// length; the stops' plain mean when they share one position).
fn average(stops: &[(f32, Rgba)]) -> Rgba {
    let mut sum = [0.0_f32; 4];
    let mut total = 0.0;
    for pair in stops.windows(2) {
        let weight = pair[1].0 - pair[0].0;
        for (c, (a, b)) in sum
            .iter_mut()
            .zip(channels(pair[0].1).into_iter().zip(channels(pair[1].1)))
        {
            *c += (a + b) / 2.0 * weight;
        }
        total += weight;
    }
    if total <= 0.0 {
        sum = [0.0; 4];
        for &(_, color) in stops {
            for (c, v) in sum.iter_mut().zip(channels(color)) {
                *c += v;
            }
        }
        total = stops.len() as f32;
    }
    let [r, g, b, a] = sum.map(|c| (c / total).round() as u8);
    Rgba { r, g, b, a }
}

fn channels(c: Rgba) -> [f32; 4] {
    [
        f32::from(c.r),
        f32::from(c.g),
        f32::from(c.b),
        f32::from(c.a),
    ]
}

/// The stops of the `0..=1` line: those inside it, plus the colour where the line starts
/// and ends when stops lie past it (interpolated between the stops either side).
fn cut_to_line(stops: &[(f32, Rgba)]) -> Vec<(f32, Rgba)> {
    let at = |t: f32| -> Rgba {
        let after = stops.iter().position(|&(pos, _)| pos > t);
        match after {
            None => stops[stops.len() - 1].1,
            Some(0) => stops[0].1,
            Some(i) => {
                let ((p0, c0), (p1, c1)) = (stops[i - 1], stops[i]);
                let f = (t - p0) / (p1 - p0);
                let mix =
                    |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * f).round() as u8;
                Rgba {
                    r: mix(c0.r, c1.r),
                    g: mix(c0.g, c1.g),
                    b: mix(c0.b, c1.b),
                    a: mix(c0.a, c1.a),
                }
            }
        }
    };
    let mut out = vec![(0.0, at(0.0))];
    out.extend(
        stops
            .iter()
            .copied()
            .filter(|&(pos, _)| pos > 0.0 && pos < 1.0),
    );
    out.push((1.0, at(1.0)));
    // A stop exactly on an end keeps its own colour there (a hard stop at 0 or 1).
    if let Some(&(_, c)) = stops.iter().rev().find(|&&(pos, _)| pos == 0.0) {
        out[0].1 = c;
    }
    if let Some(&(_, c)) = stops.iter().find(|&&(pos, _)| pos == 1.0) {
        let last = out.len() - 1;
        out[last].1 = c;
    }
    out
}

/// A `linear-gradient(...)` / `repeating-linear-gradient(...)` from `background-image`
/// (the `background` shorthand sets it), or `None` (no gradient / `radial-` / `conic-`
/// unsupported / unparsable). Syntax: `linear-gradient( [<angle> | to <side/corner>]? ,
/// <color> [<length-percentage>{1,2}]? , ...)`. The direction defaults to `to bottom`
/// (180°).
fn linear_gradient_of(s: &ComputedStyle, font_size: f32) -> Option<GradientSpec> {
    let (inner, repeating) = linear_gradient_inner(s)?;
    let mut parts = top_level_comma_split(inner);
    let first = parts.next()?;
    // Leading angle / `to <side>`, else `first` is actually the first colour stop.
    let (angle, first_stop) = match parse_gradient_direction(first) {
        Some(a) => (a, None),
        None => (180.0, Some(first)),
    };
    let mut stops = Vec::new();
    for token in first_stop.into_iter().chain(parts) {
        stops.extend(parse_gradient_stop(token, font_size)?);
    }
    (stops.len() >= 2).then_some(GradientSpec {
        angle_deg: angle,
        stops,
        repeating,
    })
}

/// The balanced text inside the first `linear-gradient(...)` of a box's
/// `background-image` and whether it is a `repeating-linear-gradient(...)`, or `None` if
/// there is none.
fn linear_gradient_inner(s: &ComputedStyle) -> Option<(&str, bool)> {
    let raw = s.get("background-image").map(str::trim)?;
    let at = raw.find("linear-gradient(")?;
    let repeating = raw[..at].ends_with("repeating-");
    let inner = &raw[at + "linear-gradient(".len()..];
    // Take up to the matching close paren (the gradient's own parens are balanced).
    Some((balanced_paren_slice(inner)?, repeating))
}

/// The substring up to the paren that closes the one just opened before `s`
/// (depth starts at 1). Handles `rgb(...)`/nested funcs inside a gradient.
fn balanced_paren_slice(s: &str) -> Option<&str> {
    let mut depth = 1i32;
    for (i, b) in s.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[..i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// A gradient direction token → CSS angle in degrees (0 = to top, clockwise), or
/// `None` if the token isn't a direction (so the caller treats it as a colour stop).
fn parse_gradient_direction(tok: &str) -> Option<f32> {
    let t = tok.trim();
    if let Some(deg) = t.strip_suffix("deg") {
        return deg.trim().parse::<f32>().ok();
    }
    let sides = t
        .strip_prefix("to ")?
        .split_whitespace()
        .collect::<Vec<_>>();
    let angle = match sides.as_slice() {
        ["top"] => 0.0,
        ["right"] => 90.0,
        ["bottom"] => 180.0,
        ["left"] => 270.0,
        // Corners: 45° diagonals (exact CSS corner math is aspect-dependent; this is
        // the common visual approximation).
        ["top", "right"] | ["right", "top"] => 45.0,
        ["bottom", "right"] | ["right", "bottom"] => 135.0,
        ["bottom", "left"] | ["left", "bottom"] => 225.0,
        ["top", "left"] | ["left", "top"] => 315.0,
        _ => return None,
    };
    Some(angle)
}

/// Parse one gradient stop token (`<color> [<length-percentage>{1,2}]?`) into its
/// stops: one, or two at the two positions of a double-position stop. `None` if the
/// token names no colour or a position does not parse.
fn parse_gradient_stop(tok: &str, font_size: f32) -> Option<Vec<StopSpec>> {
    let mut parts = css_value_tokens(tok).into_iter();
    let color = parse_color(parts.next()?)?;
    let positions: Vec<LengthPct> = parts
        .map(|p| parse_length_pct(p, font_size).filter(|l| *l != LengthPct::Auto))
        .collect::<Option<_>>()?;
    Some(match positions.as_slice() {
        [] => vec![StopSpec { color, pos: None }],
        [one] => vec![StopSpec {
            color,
            pos: Some(*one),
        }],
        [a, b] => vec![
            StopSpec {
                color,
                pos: Some(*a),
            },
            StopSpec {
                color,
                pos: Some(*b),
            },
        ],
        _ => return None,
    })
}

/// The default position for stop `i` of `n` when it carries no explicit one: the
/// endpoints pin to 0 and 1, interior stops stay unresolved (`None`).
fn endpoint_default(i: usize, n: usize) -> Option<f32> {
    match i {
        0 => Some(0.0),
        _ if i == n - 1 => Some(1.0),
        _ => None,
    }
}

/// Fill unpositioned interior stops by even interpolation between the nearest
/// resolved neighbours (endpoints already pinned to 0/1 by the caller).
fn fill_position_gaps(positions: &mut [Option<f32>]) {
    let n = positions.len();
    let mut i = 0;
    while i < n {
        if positions[i].is_some() {
            i += 1;
            continue;
        }
        let prev = positions[..i]
            .iter()
            .rposition(std::option::Option::is_some)
            .unwrap_or(0);
        let next = (i..n).find(|&k| positions[k].is_some()).unwrap_or(n - 1);
        let (p0, p1) = (
            positions[prev].unwrap_or(0.0),
            positions[next].unwrap_or(1.0),
        );
        let span = (next - prev).max(1) as f32;
        for (step, slot) in positions[prev + 1..next].iter_mut().enumerate() {
            // `step + 1` is the stop's distance (in stop count) from `prev`.
            *slot = Some(p0 + (p1 - p0) * ((step + 1) as f32 / span));
        }
        i = next;
    }
}

/// The first (topmost) `box-shadow` layer for the legacy fragment field:
/// `[inset]? <ox> <oy> <blur>? <spread>? <color>?` in any color position.
/// Complete screenshot paint lists use [`box_shadow_layers`].
/// `None` for `none`/absent/malformed (needs at least the two offset lengths).
/// The color defaults to the box's `color` (CSS `currentColor`).
fn box_shadow_of(s: &ComputedStyle, fs: f32) -> Option<super::fragment::BoxShadow> {
    let value = s.get("box-shadow")?.trim();
    if is_none_keyword(value) {
        return None;
    }
    let first = top_level_comma_split(value).next()?;
    resolve_shadow_layer(first, s, fs)
}

/// Every computed `box-shadow` layer, in CSS order (the first is topmost).
/// This additive paint seam leaves [`BoxStyle::box_shadow`] and the public
/// fragment's single-shadow representation unchanged.
#[must_use]
pub fn box_shadow_layers(s: &ComputedStyle, ctx: ResolveCtx) -> Vec<super::fragment::BoxShadow> {
    let Some(value) = s.get("box-shadow").filter(|v| !is_none_keyword(v.trim())) else {
        return Vec::new();
    };
    let fs = resolve_font_size(s, ctx.parent_font_size);
    top_level_comma_split(value)
        .filter_map(|layer| resolve_shadow_layer(layer, s, fs))
        .collect()
}

fn resolve_shadow_layer(
    layer: &str,
    s: &ComputedStyle,
    fs: f32,
) -> Option<super::fragment::BoxShadow> {
    let parts = parse_shadow_parts(layer, fs);
    if parts.lengths.len() < 2 {
        return None;
    }
    let lengths = parts.lengths;
    Some(super::fragment::BoxShadow {
        offset_x: lengths[0].round() as i32,
        offset_y: lengths[1].round() as i32,
        blur: lengths.get(2).copied().unwrap_or(0.0).max(0.0).round() as u32,
        spread: lengths.get(3).copied().unwrap_or(0.0).round() as i32,
        color: parts
            .color
            .unwrap_or_else(|| s.get("color").and_then(parse_color).unwrap_or(Rgba::BLACK)),
        inset: parts.inset,
    })
}

/// The raw pieces of one `box-shadow` layer: the `inset` flag, the offset/blur/
/// spread lengths in source order, and an explicit colour if the layer names one.
struct ShadowParts {
    inset: bool,
    lengths: Vec<f32>,
    color: Option<Rgba>,
}

/// Classify the whitespace tokens of a single `box-shadow` layer into a
/// [`ShadowParts`] (the `inset` keyword, `<length>`s, and a colour).
fn parse_shadow_parts(layer: &str, fs: f32) -> ShadowParts {
    let mut parts = ShadowParts {
        inset: false,
        lengths: Vec::new(),
        color: None,
    };
    for tok in css_value_tokens(layer) {
        classify_shadow_token(tok, fs, &mut parts);
    }
    parts
}

/// Fold one `box-shadow` token into `parts`: `inset`, a `<length>` (`0`, or any
/// `parse_px`-able value), or a colour. Anything else is ignored.
fn classify_shadow_token(tok: &str, fs: f32, parts: &mut ShadowParts) {
    if tok.eq_ignore_ascii_case("inset") {
        parts.inset = true;
    } else if tok == "0" {
        parts.lengths.push(0.0);
    } else if let Some(px) = parse_px(tok, fs) {
        parts.lengths.push(px);
    } else if let Some(c) = parse_color(tok) {
        parts.color = Some(c);
    }
}

/// Split a CSS value on top-level commas, keeping parenthesized groups
/// (`rgba(0, 0, 0, .2)`) intact. Used to separate `box-shadow` layers.
fn top_level_comma_split(value: &str) -> impl Iterator<Item = &str> {
    let bytes = value.as_bytes();
    let mut parts = Vec::new();
    let (mut start, mut depth) = (0usize, 0i32);
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth == 0 => {
                parts.push(value[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(value[start..].trim());
    parts.into_iter().filter(|p| !p.is_empty())
}

/// The used background colour: the `background-color` longhand (the cascade expands
/// the `background` shorthand into its longhands, miaskiewicz/turbo-dom#256).
fn background_of(s: &ComputedStyle) -> Option<Rgba> {
    s.get("background-color").and_then(parse_color)
}

/// Whether a box paints any background: a visible colour or a `url(...)`/gradient
/// `background-image` — the test for which element's
/// background propagates to the canvas (CSS Backgrounds 3 §2.11.2).
pub(crate) fn has_background(s: &ComputedStyle) -> bool {
    let image = |v: &str| v.contains("url(") || v.contains("gradient(");
    background_of(s).is_some_and(|c| c.a > 0) || s.get("background-image").is_some_and(image)
}

/// Move a box's background colour to the canvas: return it (`None` when transparent
/// or absent) and drop the `background-color` longhand (its images stay on the box).
pub(crate) fn take_background_color(s: &mut ComputedStyle) -> Option<Rgba> {
    let color = background_of(s).filter(|c| c.a > 0);
    s.remove("background-color");
    color
}

/// Split a CSS value into top-level tokens, keeping parenthesized groups
/// (`rgb(1, 2, 3)`, `url(a b)`) whole so a functional value isn't torn apart at
/// its inner spaces/commas. Shared by the `background`/`background-image`
/// shorthand readers.
pub(crate) fn css_value_tokens(value: &str) -> Vec<&str> {
    let bytes = value.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        i = scan_value_token(bytes, i);
        tokens.push(&value[start..i]);
    }
    tokens
}

/// The index just past the value token starting at `i`: run until unnested
/// whitespace, keeping parenthesized groups (`rgb(1, 2, 3)`) whole.
fn scan_value_token(bytes: &[u8], mut i: usize) -> usize {
    let mut depth = 0i32;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b if b.is_ascii_whitespace() && depth == 0 => break,
            _ => {}
        }
        i += 1;
    }
    i
}

fn box_sizing_of(s: &ComputedStyle) -> BoxSizing {
    match s.get("box-sizing").map(str::trim) {
        Some("border-box") => BoxSizing::BorderBox,
        _ => BoxSizing::ContentBox,
    }
}

/// Resolve a [`ComputedStyle`] into a typed [`BoxStyle`] for layout.
#[must_use]
pub fn resolve_box_style(s: &ComputedStyle, ctx: ResolveCtx) -> BoxStyle {
    resolve_box_style_with_edges(s, ctx).style
}

pub(crate) fn resolve_box_style_with_edges(s: &ComputedStyle, ctx: ResolveCtx) -> ResolvedMetrics {
    crate::hot!("layout.resolve_box_style");
    let fs = resolve_font_size(s, ctx.parent_font_size);
    let edges = TypedEdges::parse(s, fs);
    ResolvedMetrics {
        style: resolve_box_metrics(s, fs, ctx, edges),
        edges,
    }
}

/// The used values a text run reads; frame and paint-box properties are not needed.
#[derive(Debug, PartialEq)]
pub(crate) struct TextRunStyle {
    pub font_families: Vec<String>,
    pub font_weight: u16,
    pub italic: bool,
    pub font_size: f32,
    pub line_height: Option<f32>,
    pub letter_spacing: f32,
    pub color: Rgba,
    pub vertical_align: VAlign,
}

/// Reuse the box resolver's text semantics without parsing borders, backgrounds,
/// transforms and dimensions for every inline run.
#[must_use]
pub(crate) fn resolve_text_run_style(s: &ComputedStyle, parent_font_size: f32) -> TextRunStyle {
    crate::hot!("layout.resolve_text_style");
    let fs = resolve_font_size(s, parent_font_size);
    TextRunStyle {
        font_families: font_families(s),
        font_weight: font_weight(s),
        italic: font_italic(s),
        font_size: fs,
        line_height: line_height(s, fs),
        letter_spacing: letter_spacing(s, fs),
        color: colour_of(s),
        vertical_align: vertical_align_of(s),
    }
}

/// Whether `resolve_box_style(s, ctx)` is the same for every `ctx` — i.e. the box
/// uses no relative units and has an absolute, present `font-size` (so its font
/// size, and every `em` derived from it, is fixed rather than inherited from the
/// context). When true a box may resolve its style once and reuse it across the
/// measure and placement passes; otherwise it must re-resolve per call.
pub(crate) fn is_ctx_independent(s: &ComputedStyle) -> bool {
    s.has_no_relative_units() && font_size_absolute(s)
}

fn font_size_absolute(s: &ComputedStyle) -> bool {
    matches!(
        s.get("font-size").and_then(parse_raw),
        Some(RawLength::Abs(_))
    )
}

// Typed HTML lengths become physical LayoutUnits before box placement. The
// cached unquantized style and generic/PDF policy remain reusable.
pub(crate) fn html_used_value(value: f32, scale: Option<f32>) -> f32 {
    match scale {
        Some(scale) => (value * (64.0 * scale)).trunc() / (64.0 * scale),
        None => value,
    }
}

pub(crate) fn quantize_html_box_style(style: &mut BoxStyle, scale: Option<f32>) {
    for edges in [&mut style.margin, &mut style.padding] {
        for value in [
            &mut edges.top,
            &mut edges.right,
            &mut edges.bottom,
            &mut edges.left,
        ] {
            *value = html_used_value(*value, scale);
        }
    }
    for length in [
        &mut style.inset_top,
        &mut style.inset_right,
        &mut style.inset_bottom,
        &mut style.inset_left,
        &mut style.width,
        &mut style.height,
        &mut style.min_width,
        &mut style.max_width,
        &mut style.min_height,
        &mut style.max_height,
    ] {
        if let LengthPct::Px(value) = length {
            *value = html_used_value(*value, scale);
        }
    }
}

#[cfg(test)]
mod calc_aspect_tests {
    use super::*;

    #[test]
    fn exponent_lengths_keep_their_exponent() {
        // How a huge length serializes (`3.40282e+38px`); `e` without digits is a unit.
        assert_eq!(parse_raw("1e+3px"), Some(RawLength::Abs(1000.0)));
        assert_eq!(parse_raw("2e-1px"), Some(RawLength::Abs(0.2)));
        assert_eq!(parse_raw("1e2px"), Some(RawLength::Abs(100.0)));
        assert_eq!(parse_raw("2em"), Some(RawLength::Em(2.0)));
        assert_eq!(parse_raw("2e+px"), None);
        assert_eq!(parse_raw("em"), None);
    }

    #[test]
    fn an_infinite_radius_fits_the_box_as_a_pill() {
        // R2 #5: `inf * 0` used to make NaN radii; Chrome clamps it to a LayoutUnit.
        let inf = CornerRadius {
            h: LengthPct::Px(f32::INFINITY),
            v: LengthPct::Px(f32::INFINITY),
        };
        let radii = resolve_radii(&[inf; 4], 200.0, 50.0);
        assert_eq!(
            radii.top_left,
            super::super::fragment::CornerRadii { h: 25.0, v: 25.0 }
        );
        assert_eq!(radii.as_uniform(), Some(25.0));
    }

    #[test]
    fn calc_mixing_percent_and_px_becomes_calc_and_resolves() {
        let lp = parse_length_pct("calc(100% - 616px)", 16.0).expect("calc");
        assert_eq!(
            lp,
            LengthPct::Calc {
                pct: 100.0,
                px: -616.0
            }
        );
        // 100% of 1280 minus 616 = 664.
        assert_eq!(lp.resolve(1280.0), Some(664.0));
    }

    #[test]
    fn calc_addition_and_leading_percent_offset() {
        let lp = parse_length_pct("calc(66.66667% - 48px)", 16.0).expect("calc");
        match lp {
            LengthPct::Calc { pct, px } => {
                assert!((pct - 66.66667).abs() < 1e-3);
                assert_eq!(px, -48.0);
            }
            other => panic!("expected Calc, got {other:?}"),
        }
        // `+` path (and an em term folded into px against the 16px font).
        assert_eq!(
            parse_length_pct("calc(50% + 1em)", 16.0),
            Some(LengthPct::Calc {
                pct: 50.0,
                px: 16.0
            })
        );
    }

    #[test]
    fn pure_px_calc_stays_px_pure_percent_stays_pct() {
        assert_eq!(
            parse_length_pct("calc(10px + 5px)", 16.0),
            Some(LengthPct::Px(15.0))
        );
        assert_eq!(
            parse_length_pct("calc(30% + 20%)", 16.0),
            Some(LengthPct::Pct(50.0))
        );
    }

    #[test]
    fn calc_with_unsupported_operator_or_bad_term_is_none() {
        assert_eq!(
            parse_length_pct("calc(100% * 2)", 16.0),
            Some(LengthPct::Pct(200.0))
        );
        assert_eq!(parse_length_pct("calc(100% - foo)", 16.0), None); // bad term
        assert_eq!(parse_length_pct("calc()", 16.0), None); // empty
    }

    #[test]
    fn aspect_ratio_forms() {
        assert_eq!(parse_aspect_ratio("1"), Some(1.0));
        assert_eq!(parse_aspect_ratio("16 / 9"), Some(16.0 / 9.0));
        assert_eq!(parse_aspect_ratio("auto 16/9"), Some(16.0 / 9.0));
        assert_eq!(parse_aspect_ratio("auto"), None);
        assert_eq!(parse_aspect_ratio("0"), None); // non-positive
        assert_eq!(parse_aspect_ratio("1/0"), None); // zero denominator
        assert_eq!(parse_aspect_ratio("wide"), None); // not a number
    }
}

#[cfg(test)]
mod box_shadow_tests {
    use super::*;

    fn shadow(value: &str) -> Option<super::super::fragment::BoxShadow> {
        let s = ComputedStyle::from_pairs([("box-shadow", value), ("color", "#123456")]);
        box_shadow_of(&s, 16.0)
    }

    #[test]
    fn additive_layer_reader_preserves_legacy_first_shadow_and_css_order() {
        let style = ComputedStyle::from_pairs([
            ("color", "#123456"),
            ("font-size", "20px"),
            (
                "box-shadow",
                "1em 2em rgba(255, 0, 0, .5), inset -1px 0 currentColor, 0 0 3px 4px blue",
            ),
        ]);
        let layers = box_shadow_layers(
            &style,
            ResolveCtx {
                parent_font_size: 16.0,
                cb_width: 200.0,
            },
        );
        assert_eq!(layers.len(), 3);
        assert_eq!(Some(layers[0]), box_shadow_of(&style, 20.0));
        assert_eq!((layers[0].offset_x, layers[0].offset_y), (20, 40));
        assert!(layers[1].inset);
        assert_eq!(
            layers[1].color,
            Rgba {
                r: 0x12,
                g: 0x34,
                b: 0x56,
                a: 255
            }
        );
        assert_eq!(
            layers[2].color,
            Rgba {
                r: 0,
                g: 0,
                b: 255,
                a: 255
            }
        );
        for value in ["none", "", "red"] {
            let style = ComputedStyle::from_pairs([("box-shadow", value)]);
            assert_eq!(
                box_shadow_layers(
                    &style,
                    ResolveCtx {
                        parent_font_size: 16.0,
                        cb_width: 100.0
                    }
                )
                .as_slice(),
                &[]
            );
        }
    }

    #[test]
    fn parses_offsets_blur_spread_and_color() {
        let sh = shadow("2px 4px 8px 1px rgba(0,0,0,0.5)").expect("shadow");
        assert_eq!((sh.offset_x, sh.offset_y), (2, 4));
        assert_eq!((sh.blur, sh.spread), (8, 1));
        assert_eq!((sh.color.r, sh.color.a), (0, 128)); // 0.5·255 = 127.5 → 128
        assert!(!sh.inset);
    }

    #[test]
    fn color_defaults_to_currentcolor_and_zero_is_a_valid_length() {
        // No color token → the box's `color` (#123456). Bare `0` counts as a length.
        let sh = shadow("0 0 4px").expect("shadow");
        assert_eq!((sh.offset_x, sh.offset_y, sh.blur), (0, 0, 4));
        assert_eq!((sh.color.r, sh.color.g, sh.color.b), (0x12, 0x34, 0x56));
    }

    #[test]
    fn inset_keyword_and_leading_color_both_parse() {
        let sh = shadow("inset #f00 3px 3px").expect("shadow");
        assert!(sh.inset);
        assert_eq!((sh.offset_x, sh.offset_y, sh.color.r), (3, 3, 255));
    }

    #[test]
    fn first_layer_wins_and_none_or_partial_yields_none() {
        // Comma-split: the first (topmost) layer is kept.
        assert_eq!(shadow("1px 1px red, 9px 9px blue").unwrap().offset_x, 1);
        assert!(shadow("none").is_none());
        assert!(shadow("2px").is_none()); // needs both offsets
    }
}

#[cfg(test)]
mod gradient_tests {
    use super::*;

    fn grad(value: &str) -> Option<super::super::fragment::LinearGradient> {
        linear_gradient_of(
            &ComputedStyle::from_pairs([("background-image", value)]),
            16.0,
        )?
        .resolve(100.0, 100.0)
    }

    /// A painted stop: `(pos, r, g, b, a)`.
    type Painted = (f32, u8, u8, u8, u8);

    #[test]
    fn a_too_fine_repeating_gradient_paints_its_length_weighted_average() {
        // Mutation audit 0.7.0: 2000 periods x 4 stops over the 100px line exceed
        // MAX_REPEATED_STOPS, so the line is the average colour, each segment weighted by
        // its length (red 0.01px, blue 0.04px). No Chrome oracle: Chrome samples one
        // colour per pixel at such periods (it aliases), so this pins the documented
        // memory-capped fallback.
        let g = grad(
            "repeating-linear-gradient(90deg,#ff0000 0,#ff0000 0.01px,#0000ff 0.01px,#0000ff 0.05px)",
        )
        .unwrap();
        let painted: Vec<Painted> = g
            .stops
            .iter()
            .map(|s| (s.pos, s.color.r, s.color.g, s.color.b, s.color.a))
            .collect();
        assert_eq!(painted, [(0.0, 51, 0, 204, 255), (1.0, 51, 0, 204, 255)]);
    }

    /// Each stop of `value` painted over `w x h`.
    fn painted(value: &str, (w, h): (f32, f32)) -> Option<Vec<Painted>> {
        let spec = linear_gradient_of(
            &ComputedStyle::from_pairs([("background-image", value)]),
            10.0,
        )?;
        let g = spec.resolve(w, h)?;
        Some(
            g.stops
                .iter()
                .map(|s| (s.pos, s.color.r, s.color.g, s.color.b, s.color.a))
                .collect(),
        )
    }

    #[test]
    fn length_and_hard_stops_resolve_on_the_gradient_line() {
        // miaskiewicz/turbo-dom#264: 20px and 5em (font-size 10px) on a 200px line.
        assert_eq!(
            painted(
                "linear-gradient(90deg, #f00 20px, #00f 20px 5em, #0f0 5em)",
                (200.0, 40.0)
            )
            .unwrap(),
            [
                (0.0, 255, 0, 0, 255),
                (0.1, 255, 0, 0, 255),
                (0.1, 0, 0, 255, 255),
                (0.25, 0, 0, 255, 255),
                (0.25, 0, 255, 0, 255),
                (1.0, 0, 255, 0, 255),
            ]
        );
        // A position before an earlier one moves up to it; a percentage past the line
        // is cut at its end with the colour there.
        assert_eq!(
            painted(
                "linear-gradient(#000 50%, #fff 10%, #000 150%)",
                (10.0, 10.0)
            )
            .unwrap(),
            [
                (0.0, 0, 0, 0, 255),
                (0.5, 0, 0, 0, 255),
                (0.5, 255, 255, 255, 255),
                (1.0, 128, 128, 128, 255),
            ]
        );
        // A stop before the line's start: the colour where it starts.
        assert_eq!(
            painted("linear-gradient(#000 -100%, #fff 100%)", (10.0, 10.0)).unwrap(),
            [(0.0, 128, 128, 128, 255), (1.0, 255, 255, 255, 255)]
        );
        // Three positions, or `auto`, is not a stop; a box with no line paints nothing.
        assert!(painted("linear-gradient(#000 1px 2px 3px, #fff)", (10.0, 10.0)).is_none());
        assert!(painted("linear-gradient(#000 auto, #fff)", (10.0, 10.0)).is_none());
        assert!(painted("linear-gradient(90deg, #000, #fff)", (0.0, 0.0)).is_none());
    }

    #[test]
    fn repeating_gradients_unroll_over_the_line() {
        let stops = painted(
            "repeating-linear-gradient(90deg, #f00 0 10px, #00f 10px 20px)",
            (40.0, 10.0),
        )
        .unwrap();
        let colour = |s: &Painted| (s.0, s.1, s.3);
        assert_eq!(
            stops.iter().map(colour).collect::<Vec<_>>(),
            [
                (0.0, 255, 0),
                (0.25, 255, 0),
                (0.25, 0, 255),
                (0.5, 0, 255),
                (0.5, 255, 0),
                (0.75, 255, 0),
                (0.75, 0, 255),
                (1.0, 0, 255),
            ]
        );
        // A zero period, or one too fine to unroll, paints the average colour.
        let flat = |v| painted(v, (100.0, 100.0)).unwrap();
        assert_eq!(
            flat("repeating-linear-gradient(#f00 5px, #00f 5px)"),
            [(0.0, 128, 0, 128, 255), (1.0, 128, 0, 128, 255)]
        );
        assert_eq!(
            flat("repeating-linear-gradient(#f00 0, #00f 0.01px)"),
            [(0.0, 128, 0, 128, 255), (1.0, 128, 0, 128, 255)]
        );
        // A repeat shifted off the line's start is cut at both ends.
        let shifted = flat("repeating-linear-gradient(#000 25px, #fff 75px)");
        assert_eq!(shifted.first(), Some(&(0.0, 127, 127, 127, 255)));
        assert_eq!(shifted.last(), Some(&(1.0, 128, 128, 128, 255)));
    }

    #[test]
    fn angle_direction_and_two_stops() {
        let g = grad("linear-gradient(90deg, #ff0000, #0000ff)").expect("gradient");
        assert_eq!(g.angle_deg, 90.0);
        assert_eq!(g.stops.len(), 2);
        assert_eq!((g.stops[0].color.r, g.stops[0].pos), (255, 0.0));
        assert_eq!((g.stops[1].color.b, g.stops[1].pos), (255, 1.0));
    }

    #[test]
    fn to_side_keywords_map_to_angles_and_default_is_to_bottom() {
        assert_eq!(
            grad("linear-gradient(to right, red, blue)")
                .unwrap()
                .angle_deg,
            90.0
        );
        assert_eq!(
            grad("linear-gradient(to top, red, blue)")
                .unwrap()
                .angle_deg,
            0.0
        );
        // No direction token → defaults to 180° (to bottom); first token is a stop.
        let g = grad("linear-gradient(red, blue)").unwrap();
        assert_eq!(g.angle_deg, 180.0);
        assert_eq!(g.stops.len(), 2);
    }

    #[test]
    fn explicit_percent_stops_and_even_spread_of_the_middle() {
        // Middle stop has no position → evenly interpolated between 0 and 1 → 0.5.
        let g = grad("linear-gradient(180deg, #000, #888, #fff)").unwrap();
        assert_eq!(
            g.stops.iter().map(|s| s.pos).collect::<Vec<_>>(),
            vec![0.0, 0.5, 1.0]
        );
        // Honour an explicit % on the middle stop.
        let g = grad("linear-gradient(#000, #888 25%, #fff)").unwrap();
        assert_eq!(g.stops[1].pos, 0.25);
    }

    #[test]
    fn nested_rgb_commas_dont_split_stops_and_non_linear_is_none() {
        let g = grad("linear-gradient(to right, rgb(1, 2, 3), rgba(4, 5, 6, 0.5))").unwrap();
        assert_eq!(g.stops.len(), 2);
        assert_eq!(g.stops[1].color.a, 128);
        assert!(grad("radial-gradient(red, blue)").is_none());
        assert!(grad("#ffffff").is_none());
    }

    #[test]
    fn every_side_and_corner_direction_maps_to_its_angle() {
        let angle = |dir: &str| {
            grad(&format!("linear-gradient({dir}, red, blue)"))
                .unwrap()
                .angle_deg
        };
        assert_eq!(angle("to bottom"), 180.0);
        assert_eq!(angle("to left"), 270.0);
        assert_eq!(angle("to top right"), 45.0);
        assert_eq!(angle("to bottom right"), 135.0);
        assert_eq!(angle("to bottom left"), 225.0);
        assert_eq!(angle("to top left"), 315.0);
    }

    #[test]
    fn unknown_direction_keyword_is_not_a_direction() {
        // `to nowhere` is not a recognized direction, so it's treated as the first
        // colour stop — which names no colour, so the gradient fails to parse.
        assert!(grad("linear-gradient(to nowhere, red, blue)").is_none());
    }

    #[test]
    fn unbalanced_parens_yield_no_gradient() {
        // No closing paren -> the balanced-slice scan finds no end -> None.
        assert!(grad("linear-gradient(red, blue").is_none());
    }
}

#[cfg(test)]
mod border_longhand_tests {
    use super::*;

    #[test]
    fn border_width_longhand_overrides_shorthand_width() {
        // `border: 1px solid` gives width 1; the `border-width: 4px` longhand wins.
        let s = ComputedStyle::from_pairs([
            ("border".to_string(), "1px solid #000".to_string()),
            ("border-width".to_string(), "4px".to_string()),
        ]);
        let side = resolve_border_side(&s, BORDER_PROPERTIES[0], 16.0, true);
        assert_eq!(side.width, 4);
    }

    fn grey(v: u8) -> Rgba {
        Rgba::new(v, v, v, 255)
    }

    /// Chrome 156's inset / outset side colours (`border-inset-*` / `border-outset-*`
    /// in the paint control; miaskiewicz/turbo-dom#257): (colour, dark side, light side).
    #[test]
    fn inset_and_outset_sides_shade_like_chrome() {
        let cases = [
            (grey(0x76), grey(33), grey(202)),
            (grey(0x80), grey(44), grey(212)),
            (grey(0xff), grey(171), grey(255)),
            (
                Rgba::new(255, 0, 0, 255),
                Rgba::new(171, 0, 0, 255),
                Rgba::new(255, 0, 0, 255),
            ),
            // Too dark to darken: lightened once / twice.
            (grey(0), grey(84), grey(168)),
            (
                Rgba::new(0x10, 0x20, 0x30, 255),
                Rgba::new(44, 88, 132, 255),
                Rgba::new(72, 144, 216, 255),
            ),
            // Alpha is kept.
            (
                Rgba::new(0, 0, 0, 128),
                Rgba::new(84, 84, 84, 128),
                Rgba::new(168, 168, 168, 128),
            ),
        ];
        for (colour, dark, light) in cases {
            assert_eq!(border_style_colour(colour, true), dark, "{colour:?}");
            assert_eq!(border_style_colour(colour, false), light, "{colour:?}");
        }
    }

    #[test]
    fn inset_and_outset_pick_their_dark_sides_from_every_style_source() {
        let edges = |pairs: &[(&str, &str)]| {
            let s = ComputedStyle::from_pairs(
                pairs
                    .iter()
                    .map(|(k, v)| ((*k).to_string(), (*v).to_string())),
            );
            let b = resolve_borders(&s, 16.0);
            [b.top, b.right, b.bottom, b.left].map(|side| side.color.map(|c| c.r))
        };
        let (d, l, w) = (Some(33), Some(202), Some(0x76));
        assert_eq!(edges(&[("border", "2px inset #767676")]), [d, l, l, d]);
        assert_eq!(edges(&[("border", "2px outset #767676")]), [l, d, d, l]);
        // A vertical box's sides name its logical space's: `vertical-rl`'s top side is
        // the physical right, its left side the physical top.
        assert_eq!(
            edges(&[
                ("border", "2px inset #767676"),
                ("writing-mode", "vertical-rl")
            ]),
            [l, l, d, d]
        );
        // `border-<side>` and the `border-<side>-style` longhand override the shorthand.
        assert_eq!(
            edges(&[
                ("border", "2px inset #767676"),
                ("border-top", "2px solid #767676"),
                ("border-left-style", "outset"),
            ]),
            [w, l, l, l]
        );
        // No style is left as is; a colourless inset border paints Chrome's
        // #9a9a9a / #eeeeee `currentcolor` pair (miaskiewicz/turbo-dom#303).
        assert_eq!(edges(&[("border", "2px #767676")]), [w, w, w, w]);
        let (d0, l0) = (Some(154), Some(238));
        assert_eq!(edges(&[("border", "2px inset")]), [d0, l0, l0, d0]);
        let red = |pairs: &[(&str, &str)]| edges(&[pairs, &[("color", "#ff0000")]].concat());
        assert_eq!(red(&[("border", "2px solid")]), [Some(255); 4]);
        assert_eq!(
            red(&[("border-width", "2px"), ("border-style", "solid")]),
            [Some(255); 4]
        );
        assert_eq!(
            red(&[
                ("border", "2px solid #00ff00"),
                ("border-top-color", "currentColor")
            ]),
            [Some(255), Some(0), Some(0), Some(0)]
        );
        // An unbordered side stays colourless.
        assert_eq!(red(&[]), [None; 4]);
    }
}

#[cfg(test)]
mod transform_tests {
    use super::*;

    fn xf(value: &str) -> Option<RawTransform> {
        transform_of(&ComputedStyle::from_pairs([("transform", value)]), 16.0)
    }

    #[test]
    fn translate_keeps_length_percentage_offsets() {
        let t = xf("translate(20px, 30px)").expect("xf");
        assert_eq!(t.linear, [1.0, 0.0, 0.0, 1.0]); // identity linear
        assert_eq!(t.tx, LengthPct::Px(20.0));
        assert_eq!(t.ty, LengthPct::Px(30.0));
        // Single-axis + percentage (the `translate(-50%,-50%)` centring idiom).
        let t = xf("translateY(-50%)").unwrap();
        assert_eq!(t.ty, LengthPct::Pct(-50.0));
        assert_eq!(t.tx, LengthPct::Px(0.0));
    }

    fn origin(value: &str) -> (LengthPct, LengthPct) {
        transform_origin_of(
            &ComputedStyle::from_pairs([("transform-origin", value)]),
            16.0,
        )
    }

    #[test]
    fn transform_origin_maps_keywords_and_lengths() {
        // Absent → CSS default `50% 50%`.
        assert_eq!(
            transform_origin_of(&ComputedStyle::from_pairs([("color", "red")]), 16.0),
            (LengthPct::Pct(50.0), LengthPct::Pct(50.0))
        );
        // Keyword pair, either order → (left/top = 0%).
        assert_eq!(
            origin("top left"),
            (LengthPct::Pct(0.0), LengthPct::Pct(0.0))
        );
        assert_eq!(
            origin("left top"),
            (LengthPct::Pct(0.0), LengthPct::Pct(0.0))
        );
        // A single vertical keyword sets y; x defaults to center.
        assert_eq!(origin("top"), (LengthPct::Pct(50.0), LengthPct::Pct(0.0)));
        // Positional percentages: x then y.
        assert_eq!(
            origin("100% 25%"),
            (LengthPct::Pct(100.0), LengthPct::Pct(25.0))
        );
        // Mixed keyword + length: `right` binds x, the length fills y.
        assert_eq!(
            origin("right 10px"),
            (LengthPct::Pct(100.0), LengthPct::Px(10.0))
        );
    }

    #[test]
    fn rotate_builds_a_rotation_matrix() {
        let t = xf("rotate(90deg)").unwrap();
        // cos90≈0, sin90≈1 → (a,b,c,d) = (0,1,-1,0).
        assert!(t.linear[0].abs() < 1e-3 && (t.linear[1] - 1.0).abs() < 1e-3);
        assert!((t.linear[2] + 1.0).abs() < 1e-3 && t.linear[3].abs() < 1e-3);
    }

    #[test]
    fn scale_and_combined_translate_scale() {
        assert_eq!(xf("scale(2)").unwrap().linear, [2.0, 0.0, 0.0, 2.0]);
        assert_eq!(xf("scale(2, 3)").unwrap().linear, [2.0, 0.0, 0.0, 3.0]);
        // Real Nike form: leading translate then scale — split stays exact.
        let t = xf("translate3d(-50%,-50%,0) scale(10)").unwrap();
        assert_eq!(t.linear, [10.0, 0.0, 0.0, 10.0]);
        assert_eq!((t.tx, t.ty), (LengthPct::Pct(-50.0), LengthPct::Pct(-50.0)));
    }

    #[test]
    fn matrix_and_none() {
        let t = xf("matrix(1, 0, 0, 1, 12, 34)").unwrap();
        assert_eq!(t.linear, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!((t.tx, t.ty), (LengthPct::Px(12.0), LengthPct::Px(34.0)));
        assert!(xf("none").is_none());
        assert!(xf("").is_none());
    }

    #[test]
    fn skew_functions_shear_the_linear_part() {
        // skewX puts tan(angle) in the `c` slot; skewY in the `b` slot.
        let t = xf("skewX(45deg)").unwrap();
        assert!((t.linear[2] - 1.0).abs() < 1e-3, "tan45 in c: {t:?}");
        let t = xf("skewY(45deg)").unwrap();
        assert!((t.linear[1] - 1.0).abs() < 1e-3, "tan45 in b: {t:?}");
    }

    #[test]
    fn angle_units_radians_and_bare_number() {
        // `rad` is converted to degrees before rotation; cos(pi) = -1.
        let t = xf("rotate(3.14159265rad)").unwrap();
        assert!((t.linear[0] + 1.0).abs() < 1e-2, "cos(pi): {t:?}");
        // A bare number is treated as degrees.
        let t = xf("rotate(180)").unwrap();
        assert!((t.linear[0] + 1.0).abs() < 1e-2, "180 == 180deg: {t:?}");
    }

    #[test]
    fn unknown_function_contributes_nothing() {
        // An unrecognized function alone yields no transform...
        assert!(xf("perspective(500px)").is_none());
        // ...but a recognized function alongside it still parses.
        assert!(xf("rotate(10deg) perspective(1px)").is_some());
    }

    #[test]
    fn zero_translate_arg_and_trailing_token() {
        // A `0` translate arg resolves to zero length (the non-length arm).
        let t = xf("translate(0, 12px)").unwrap();
        assert_eq!(t.tx, LengthPct::Px(0.0));
        assert_eq!(t.ty, LengthPct::Px(12.0));
        // A trailing name with no `(` ends function scanning cleanly.
        let t = xf("rotate(90deg) trailing").unwrap();
        assert!(
            (t.linear[1] - 1.0).abs() < 1e-3,
            "rotate still applied: {t:?}"
        );
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;

    fn display(pairs: &[(&str, &str)]) -> Display {
        display_of(&ComputedStyle::from_pairs(pairs.iter().copied()))
    }

    #[test]
    fn inline_table_is_inline_level_until_blockified() {
        assert_eq!(
            display(&[("display", "inline-table")]),
            Display::InlineTable
        );
        for blockify in [
            ("float", "left"),
            ("float", "right"),
            ("position", "absolute"),
            ("position", "fixed"),
        ] {
            assert_eq!(
                display(&[("display", "inline-table"), blockify]),
                Display::Table
            );
        }
    }

    #[test]
    fn inline_flex_and_grid_are_inline_level_until_blockified() {
        assert_eq!(display(&[("display", "inline-flex")]), Display::InlineFlex);
        assert_eq!(display(&[("display", "inline-grid")]), Display::InlineGrid);
        assert_eq!(
            display(&[("display", "inline-flex"), ("float", "left")]),
            Display::Flex
        );
        assert_eq!(
            display(&[("display", "inline-grid"), ("position", "absolute")]),
            Display::Grid
        );
    }

    /// Review R2 layout H2: `html_default_display` returned
    /// `"table-row-group"` / `"table-column-group"` / `"table-column"` for
    /// tbody / colgroup / col, but `specified_display` had no match arms for
    /// them, so they fell through to `Display::Block` — the R1 H2 tbody fix
    /// was a no-op end-to-end. Add distinct variants + match arms so the
    /// honest Chrome keyword lands on a distinct `Display`.
    #[test]
    fn table_row_group_and_column_variants_resolve_from_their_chrome_keywords() {
        assert_eq!(
            display(&[("display", "table-row-group")]),
            Display::TableRowGroup
        );
        assert_eq!(
            display(&[("display", "table-column-group")]),
            Display::TableColumnGroup
        );
        assert_eq!(
            display(&[("display", "table-column")]),
            Display::TableColumn
        );
        // The three new variants also blockify when the box is floated /
        // absolutely positioned (CSS 2.1 §9.7): internal-table values become
        // `block`, like the pre-existing row / cell / header / footer group.
        for value in ["table-row-group", "table-column-group", "table-column"] {
            assert_eq!(
                display(&[("display", value), ("float", "left")]),
                Display::Block,
                "{value}: floated internal-table must blockify",
            );
            assert_eq!(
                display(&[("display", value), ("position", "absolute")]),
                Display::Block,
                "{value}: absolute internal-table must blockify",
            );
        }
    }

    #[test]
    fn floats_blockify_like_absolutely_positioned_boxes() {
        for value in [
            "inline",
            "inline-block",
            "table-row",
            "table-cell",
            "table-header-group",
            "table-footer-group",
        ] {
            assert_eq!(
                display(&[("display", value), ("float", "left")]),
                Display::Block,
                "{value}"
            );
            assert_eq!(
                display(&[("display", value), ("float", "none")]),
                specified_display(&ComputedStyle::from_pairs([("display", value)])),
                "{value}"
            );
        }
        for value in ["flex", "grid", "table", "list-item", "none"] {
            let specified = display(&[("display", value)]);
            assert_eq!(
                display(&[("display", value), ("float", "right")]),
                specified,
                "{value}"
            );
        }
        // `position: relative` / `sticky` and an unknown float value do not blockify.
        assert_eq!(
            display(&[("display", "inline"), ("position", "relative")]),
            Display::Inline
        );
        assert_eq!(
            display(&[("display", "inline"), ("float", "inline-start")]),
            Display::Inline
        );
    }
}

#[cfg(test)]
mod clip_tests {
    use super::{clip_keeps_nothing, clip_region, clip_region_with_inset, ComputedStyle};
    use crate::layout::fragment::ClipRect;

    fn style(pairs: &[(&str, &str)]) -> ComputedStyle {
        ComputedStyle::from_pairs(pairs.iter().copied())
    }

    #[test]
    fn linear_path_requires_exact_host_clip_context() {
        let mut original = style(&[("clip-path", "path(\"M 10 10 h100 v80 l-100 -80z\")")]);
        original.certify_html_clip_reference();
        assert!(super::polygon_spec(&original).is_none());
        let rebuilt = style(&[("clip-path", "path(\"M 10 10 h100 v80 l-100 -80z\")")]);
        for zoom in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(super::polygon_spec(
                &rebuilt
                    .clone()
                    .with_native_clip_context_from(&original, zoom)
            )
            .is_none());
        }
        let untrusted = style(&[]);
        assert!(super::polygon_spec(
            &rebuilt
                .clone()
                .with_native_clip_context_from(&untrusted, 1.0)
        )
        .is_none());
        let certified = rebuilt.with_native_clip_context_from(&original, 1.5);
        let mut changed = certified.clone();
        changed.set("clip-path", "path(\"M0 0 L1 0 L0 1z\")".into());
        assert!(super::polygon_spec(&changed).is_none());
        let repeated_close = format!("\"M0 0 {}\"", "Z ".repeat(4_000));
        assert!(super::path_clip_spec(&repeated_close, 1.0).is_none());
        let path = super::polygon_spec(&certified).unwrap();
        let one = path.resolve(300.0, 300.0, 1.0).unwrap();
        let hit = path.resolve(300.0, 300.0, 1.5).unwrap();
        assert_eq!(
            one.points,
            vec![[15.0, 15.0], [165.0, 15.0], [165.0, 135.0], [15.0, 15.0]]
        );
        assert_eq!(one, hit);
        for invalid in [
            "\u{a0}\"M0 0L1 0L0 1z\"",
            "\u{b}\"M0 0L1 0L0 1z\"",
            "evenodd,\u{a0}\"M0 0L1 0L0 1z\"",
        ] {
            assert!(super::path_clip_spec(invalid, 1.0).is_none());
        }
        assert!(
            super::path_clip_spec("evenodd , \"M0 0L1 0L0 1z\"", 1.0)
                .unwrap()
                .even_odd
        );
        {
            let invalid = "M0 0 LNaN 2";
            assert!(
                super::path_clip_spec(&format!("\"{invalid}\""), 1.0).is_none(),
                "{invalid}"
            );
        }
    }

    #[test]
    fn smooth_commands_reflect_only_compatible_predecessors() {
        let pairs = [
            (
                "M0 0 C10 20 30 40 50 50 S80 60 100 50",
                "M0 0 C10 20 30 40 50 50 C70 60 80 60 100 50",
            ),
            ("M0 0 Q20 30 40 40 T80 40", "M0 0 Q20 30 40 40 Q60 50 80 40"),
            (
                "M0 0 Q20 30 40 40 S60 50 80 40",
                "M0 0 Q20 30 40 40 C40 40 60 50 80 40",
            ),
            (
                "M0 0 C10 20 30 40 50 50 T80 40",
                "M0 0 C10 20 30 40 50 50 Q50 50 80 40",
            ),
            (
                "M10 10 c10 20 30 40 40 40 s30 10 40 0",
                "M10 10 C20 30 40 50 50 50 C60 50 80 60 90 50",
            ),
            (
                "M0 0 Q20 30 40 40 Z t80 40",
                "M0 0 Q20 30 40 40 Z Q0 0 80 40",
            ),
        ];
        for (smooth, explicit) in pairs {
            let a = super::path_clip_spec(&format!("\"{smooth}\""), 1.0)
                .unwrap()
                .resolve(200.0, 200.0, 1.0)
                .unwrap();
            let b = super::path_clip_spec(&format!("\"{explicit}\""), 1.0)
                .unwrap()
                .resolve(200.0, 200.0, 1.0)
                .unwrap();
            assert_eq!(a, b, "{smooth}");
        }
    }

    #[test]
    fn degenerate_arcs_match_lines_and_nontrivial_arcs_remain_unsupported() {
        let pairs = [
            ("M0 0 A0 20 0 0 1 130 0 L0 100 Z", "M0 0 L130 0 L0 100 Z"),
            ("M0 0 a20 0 30 1 0 130 0 L0 100 Z", "M0 0 L130 0 L0 100 Z"),
            (
                "M0 0 A20 20 0 0 1 0 0 L130 0 L0 100 Z",
                "M0 0 L0 0 L130 0 L0 100 Z",
            ),
        ];
        for (arc, line) in pairs {
            let a = super::path_clip_spec(&format!("\"{arc}\""), 1.0)
                .unwrap()
                .resolve(200.0, 200.0, 1.0)
                .unwrap();
            let b = super::path_clip_spec(&format!("\"{line}\""), 1.0)
                .unwrap()
                .resolve(200.0, 200.0, 1.0)
                .unwrap();
            assert_eq!(a, b, "{arc}");
        }
        assert!(super::path_clip_spec("\"M0 0 A20 20 0 0 1 30 30\"", 1.0).is_none());
    }

    #[test]
    fn bounded_semicircle_sweeps_and_axes() {
        for (start, end, sweep, middle) in [
            ("0 50", "100 50", 1, [50.0, 0.0]),
            ("0 50", "100 50", 0, [50.0, 100.0]),
            ("50 0", "50 100", 1, [100.0, 50.0]),
            ("50 0", "50 100", 0, [0.0, 50.0]),
            ("100 50", "0 50", 1, [50.0, 100.0]),
            ("50 100", "50 0", 1, [0.0, 50.0]),
        ] {
            let shape =
                super::path_clip_spec(&format!("\"M{start} A50 50 0 0 {sweep} {end} Z\""), 1.0)
                    .unwrap()
                    .resolve(200.0, 200.0, 1.0)
                    .unwrap();
            assert!(shape.approximate_arc);
            assert_eq!(shape.points.len(), 113);
            assert!((shape.points[56][0] - middle[0]).abs() < 0.0001);
            assert!((shape.points[56][1] - middle[1]).abs() < 0.0001);
        }
        assert!(super::path_clip_spec("\"M0 50 A50 50 0 0 1 100 50 Z\"", 2.0).is_none());
        assert!(super::path_clip_spec("\"M0 50 A50 65 0 0 1 100 50 Z\"", 1.0).is_none());
    }

    #[test]
    fn bounded_quarter_arc_flags_select_the_expected_center() {
        for (large, sweep, middle, count) in [
            (0, 1, [35.355_34, 14.644_66], 57),
            (0, 0, [14.644_66, 35.355_34], 57),
            (1, 1, [85.355_34, -35.355_34], 169),
            (1, 0, [-35.355_34, 85.355_34], 169),
        ] {
            let shape =
                super::path_clip_spec(&format!("\"M0 0 A50 50 0 {large} {sweep} 50 50 Z\""), 1.0)
                    .unwrap()
                    .resolve(200.0, 200.0, 1.0)
                    .unwrap();
            assert_eq!(shape.points.len(), count);
            let p = shape.points[count / 2];
            assert!((p[0] - middle[0]).abs() < 0.0001, "{large} {sweep}: {p:?}");
            assert!((p[1] - middle[1]).abs() < 0.0001, "{large} {sweep}: {p:?}");
        }
    }

    #[test]
    fn bounded_elliptical_arc_uses_both_radii() {
        for (large, middle, count) in [
            (0, [35.355_34, 8.786_797], 57),
            (1, [85.355_34, -21.213_203], 169),
        ] {
            let shape = super::path_clip_spec(&format!("\"M0 0 A50 30 0 {large} 1 50 30 Z\""), 1.0)
                .unwrap()
                .resolve(200.0, 200.0, 1.0)
                .unwrap();
            assert_eq!(shape.points.len(), count);
            let point = shape.points[count / 2];
            assert!((point[0] - middle[0]).abs() < 0.0001);
            assert!((point[1] - middle[1]).abs() < 0.0001);
        }
        let vertical = super::path_clip_spec("\"M50 0 A50 30 0 0 1 50 60 Z\"", 1.0)
            .unwrap()
            .resolve(200.0, 200.0, 1.0)
            .unwrap();
        assert!((vertical.points[56][0] - 100.0).abs() < 0.0001);
        assert!((vertical.points[56][1] - 30.0).abs() < 0.0001);
    }

    #[test]
    fn bounded_ellipse_axis_rotations_swap_radii() {
        let resolve = |data: &str| {
            super::path_clip_spec(&format!("\"{data}\""), 1.0)
                .unwrap()
                .resolve(200.0, 200.0, 1.0)
                .unwrap()
        };
        let expected = resolve("M0 30 A50 30 0 0 1 100 30 Z");
        for angle in [90, -90, 270, -270] {
            assert_eq!(
                resolve(&format!("M0 30 A30 50 {angle} 0 1 100 30 Z")),
                expected
            );
        }
        for angle in [180, -180, 360, -360] {
            assert_eq!(
                resolve(&format!("M0 30 A50 30 {angle} 0 1 100 30 Z")),
                expected
            );
        }
        assert!(super::path_clip_spec("\"M0 30 A50 30 45 0 1 100 30 Z\"", 1.0).is_none());
        assert!(super::path_clip_spec("\"M0 30 A30 50 450 0 1 100 30 Z\"", 1.0).is_none());
    }

    #[test]
    fn bounded_multiple_arcs_share_the_point_budget() {
        let two = super::path_clip_spec("\"M0 0 A50 30 0 0 1 50 30 A50 30 0 0 1 100 0 Z\"", 1.0)
            .unwrap()
            .resolve(200.0, 200.0, 1.0)
            .unwrap();
        assert_eq!(two.points.len(), 113);
        assert!(two.approximate_arc);
        let circle =
            super::path_clip_spec("\"M0 50 A50 50 0 0 1 100 50 A50 50 0 0 1 0 50 Z\"", 1.0)
                .unwrap()
                .resolve(200.0, 200.0, 1.0)
                .unwrap();
        assert_eq!(circle.points.len(), 225);
        assert!(super::path_clip_spec(
            "\"M0 50 A50 50 0 0 1 100 50 A50 50 0 0 1 0 50 A50 50 0 0 1 100 50 Z\"",
            1.0
        )
        .is_none());
    }

    #[test]
    fn controlled_arc_math_matches_reference_grid() {
        for i in -4096..=4096 {
            let x = std::f64::consts::TAU * f64::from(i) / 4096.0;
            let (sin, cos) = super::arc_sin_cos(x);
            assert!((sin - x.sin()).abs() < 1e-12, "sin {x}");
            assert!((cos - x.cos()).abs() < 1e-12, "cos {x}");
        }
        for i in 10..=990 {
            let q = f64::from(i) / 1000.0;
            let value = (1.0 - q) / q;
            assert!(
                (super::arc_sqrt(value) - value.sqrt()).abs() < 1e-12,
                "sqrt {q}"
            );
            if (0.01..=0.99).contains(&q) {
                let c = 1.0 - 2.0 * q;
                assert!((super::arc_acos(c) - c.acos()).abs() < 1e-11, "acos {q}");
            }
        }
    }

    #[test]
    fn general_arc_samples_match_independent_reference() {
        for (dx, dy) in [(10, 0), (11, 0), (80, 30), (99, 0), (99, 8), (-80, -30)] {
            for large in [false, true] {
                for sweep in [false, true] {
                    let input = format!(
                        "\"M0 0 A50 50 0 {} {} {dx} {dy} Z\"",
                        u8::from(large),
                        u8::from(sweep)
                    );
                    let shape = super::path_clip_spec(&input, 1.0)
                        .unwrap()
                        .resolve(200.0, 200.0, 1.0)
                        .unwrap();
                    let arc = kurbo::Arc::from_svg_arc(&kurbo::SvgArc {
                        from: (0.0, 0.0).into(),
                        to: (f64::from(dx), f64::from(dy)).into(),
                        radii: (50.0, 50.0).into(),
                        x_rotation: 0.0,
                        large_arc: large,
                        sweep,
                    })
                    .unwrap();
                    let n = shape.points.len() - 1;
                    for (i, point) in shape.points.iter().enumerate() {
                        let theta = arc.start_angle + arc.sweep_angle * (i as f64) / (n as f64);
                        let expected = [
                            arc.center.x + 50.0 * theta.cos(),
                            arc.center.y + 50.0 * theta.sin(),
                        ];
                        assert!(
                            (f64::from(point[0]) - expected[0]).abs() < 0.0001,
                            "{dx},{dy} {large} {sweep} {i}"
                        );
                        assert!(
                            (f64::from(point[1]) - expected[1]).abs() < 0.0001,
                            "{dx},{dy} {large} {sweep} {i}"
                        );
                    }
                }
            }
        }
        for (rx, ry, dx, dy) in [
            (1, 64, 0, 13),
            (1, 64, 0, 127),
            (64, 1, 13, 0),
            (64, 1, 127, 0),
        ] {
            for large in [false, true] {
                for sweep in [false, true] {
                    let input = format!(
                        "\"M0 0 A{rx} {ry} 0 {} {} {dx} {dy} Z\"",
                        u8::from(large),
                        u8::from(sweep)
                    );
                    let shape = super::path_clip_spec(&input, 1.0)
                        .unwrap()
                        .resolve(200.0, 200.0, 1.0)
                        .unwrap();
                    let arc = kurbo::Arc::from_svg_arc(&kurbo::SvgArc {
                        from: (0.0, 0.0).into(),
                        to: (f64::from(dx), f64::from(dy)).into(),
                        radii: (f64::from(rx), f64::from(ry)).into(),
                        x_rotation: 0.0,
                        large_arc: large,
                        sweep,
                    })
                    .unwrap();
                    let n = shape.points.len() - 1;
                    for (i, point) in shape.points.iter().enumerate() {
                        let theta = arc.start_angle + arc.sweep_angle * (i as f64) / (n as f64);
                        let expected = [
                            arc.center.x + f64::from(rx) * theta.cos(),
                            arc.center.y + f64::from(ry) * theta.sin(),
                        ];
                        assert!((f64::from(point[0]) - expected[0]).abs() < 0.0001);
                        assert!((f64::from(point[1]) - expected[1]).abs() < 0.0001);
                    }
                }
            }
        }
        let base = super::path_clip_spec("\"M0 10 A50 30 0 1 1 80 40 Z\"", 1.0)
            .unwrap()
            .resolve(200.0, 200.0, 1.0)
            .unwrap();
        let rotated = super::path_clip_spec("\"M0 10 A30 50 90 1 1 80 40 Z\"", 1.0)
            .unwrap()
            .resolve(200.0, 200.0, 1.0)
            .unwrap();
        assert_eq!(base, rotated);
        assert!(super::path_clip_spec("\"M0 0 A50 50 0 0 1 9 0 Z\"", 1.0).is_none());
        assert!(super::path_clip_spec("\"M0 0 A50 50 0 0 1 99 10 Z\"", 1.0).is_none());
    }

    #[test]
    fn curve_bounds_round_outward_at_large_and_small_scales() {
        use kurbo::Shape;
        for path in [
            "\"M0.00001 0 C0.00002 -0.00003 0.00008 -0.00003 0.00009 0 Z\"",
            "\"M900000 900000 C900010 900090 900090 900090 900100 900000 Z\"",
        ] {
            let shape = super::path_clip_spec(path, 1.0)
                .unwrap()
                .resolve(100.0, 100.0, 1.0)
                .unwrap();
            let [a, b] = shape.curves[1].unwrap();
            let mut bez = kurbo::BezPath::new();
            bez.move_to((f64::from(shape.points[0][0]), f64::from(shape.points[0][1])));
            bez.curve_to(
                (f64::from(a[0]), f64::from(a[1])),
                (f64::from(b[0]), f64::from(b[1])),
                (f64::from(shape.points[1][0]), f64::from(shape.points[1][1])),
            );
            bez.close_path();
            let exact = bez.bounding_box();
            let clip = shape.bounds;
            assert!(f64::from(clip.x) <= exact.x0 && f64::from(clip.y) <= exact.y0);
            assert!(
                f64::from(clip.x + clip.width) >= exact.x1
                    && f64::from(clip.y + clip.height) >= exact.y1
            );
        }
    }

    #[test]
    fn clip_region_resolves_offsets_auto_edges_and_scale() {
        let abs = ("position", "absolute");
        let region =
            |clip: &str, scale| clip_region(&style(&[abs, ("clip", clip)]), 50.0, 40.0, scale);
        let rect = |x, y, width, height| {
            Some(ClipRect {
                x,
                y,
                width,
                height,
                radii: crate::layout::fragment::BorderRadii::ZERO,
            })
        };
        assert_eq!(
            region("rect(10px,40px,30px,5px)", 1.0),
            rect(5.0, 10.0, 35.0, 20.0)
        );
        assert_eq!(
            region("rect(auto auto auto auto)", 1.0),
            rect(0.0, 0.0, 50.0, 40.0)
        );
        assert_eq!(region("rect(1px,2px,3px,0)", 2.0), rect(0.0, 2.0, 4.0, 4.0));
        // An edge past its opposite keeps nothing; a region may pass the border box.
        assert_eq!(
            region("rect(0,auto,auto,60px)", 1.0),
            rect(60.0, 0.0, 0.0, 40.0)
        );
        assert_eq!(
            region("rect(-5px,90px,auto,auto)", 1.0),
            rect(0.0, -5.0, 90.0, 45.0)
        );
        let font = style(&[abs, ("font-size", "10px"), ("clip", "rect(1em,2em,3em,0)")]);
        assert_eq!(
            clip_region(&font, 50.0, 40.0, 1.0),
            rect(0.0, 10.0, 20.0, 20.0)
        );
        // `clip` applies only to absolutely positioned boxes; invalid values do not clip.
        for pairs in [
            &[("clip", "rect(0,0,0,0)")][..],
            &[("position", "relative"), ("clip", "rect(0,0,0,0)")],
            &[abs],
            &[abs, ("clip", "auto")],
            &[abs, ("clip", "rect(0,0,0)")],
            &[abs, ("clip", "rect(10%,0,0,0)")],
            &[abs, ("clip", "rect(0,0,0,0")],
        ] {
            assert_eq!(
                clip_region(&style(pairs), 50.0, 40.0, 1.0),
                None,
                "{pairs:?}"
            );
        }
        assert!(clip_region(
            &style(&[("position", "fixed"), ("clip", "rect(0,1px,1px,0)")]),
            9.0,
            9.0,
            1.0
        )
        .is_some());
    }

    #[test]
    fn rectangular_inset_path_resolves_and_intersects_legacy_clip() {
        let rect = |x, y, width, height| {
            Some(ClipRect {
                x,
                y,
                width,
                height,
                radii: crate::layout::fragment::BorderRadii::ZERO,
            })
        };
        let region =
            |value| clip_region_with_inset(&style(&[("clip-path", value)]), 100.0, 80.0, 1.0, true);
        assert_eq!(region("inset(10px)"), rect(10.0, 10.0, 80.0, 60.0));
        assert_eq!(region("inset(10% 20%)"), rect(20.0, 8.0, 60.0, 64.0));
        assert_eq!(
            region("inset(10px 20px 30px 40px)"),
            rect(40.0, 10.0, 40.0, 40.0)
        );
        assert_eq!(region("inset(90px)"), rect(90.0, 90.0, 0.0, 0.0));
        assert_eq!(
            region("inset(10px round 5px)").unwrap().radii.as_uniform(),
            Some(5.0)
        );
        assert!(region("inset(10px round 5%)").is_some());
        let ellipses = region("inset(10px round 40% 10px / 25% 5px)")
            .unwrap()
            .radii
            .corners();
        assert_eq!((ellipses[0].h, ellipses[0].v), (40.0, 20.0));
        assert_eq!((ellipses[1].h, ellipses[1].v), (10.0, 5.0));
        let calculated =
            region("inset(calc(10% + 1px) 2px round calc(20px / 2) / calc(10px + 5%))").unwrap();
        assert_eq!(
            (
                calculated.x,
                calculated.y,
                calculated.width,
                calculated.height
            ),
            (2.0, 9.0, 96.0, 62.0)
        );
        assert_eq!(
            (calculated.radii.top_left.h, calculated.radii.top_left.v),
            (10.0, 14.0)
        );
        for invalid in [
            "inset(calc(1px+2px))",
            "inset(calc(1.px + 2px))",
            "inset(calc(1px\u{a0}+ 2px))",
            "inset(calc(1px + 2deg))",
            "inset(calc(1px / 0))",
            "inset(calc(1px + 2px)",
        ] {
            assert_eq!(region(invalid), None, "{invalid}");
        }
        assert_eq!(region("inset(10px round -5px)"), None);
        assert_eq!(region("inset(10px round 5px / -2%)"), None);
        assert_eq!(region("inset(10px round 1px 2px 3px 4px 5px)"), None);
        assert_eq!(region("inset(10px round 1px / 2px / 3px)"), None);
        let narrow = style(&[("clip-path", "xywh(0.125px 0px 0.125px 1px)")]);
        let clip = clip_region_with_inset(&narrow, 1_000_000.0, 100.0, 1.0, true).unwrap();
        assert_eq!(clip.x, 0.125);
        assert_eq!(clip.width, 0.125);
        assert_eq!(region("inset(auto)"), None);
        assert!(!style(&[("clip-path", "inset(5px)")]).has_html_clip_reference());
        assert_eq!(region("inset(5)"), None);
        assert_eq!(region("inset(1.px)"), None);
        assert_eq!(region("inset(1px\u{a0}2px)"), None);
        assert_eq!(region("inset(1px\u{b}2px)"), None);
        assert!(region("circle(50%)").is_some());
        assert_eq!(region("circle(-10px)"), None);
        assert_eq!(region("circle(1e38px)"), None);
        assert_eq!(region("ellipse(1px)"), None);
        assert_eq!(region("circle(20px at 10% 20% 30%)"), None);
        assert_eq!(
            clip_region_with_inset(
                &style(&[
                    ("position", "absolute"),
                    ("clip", "rect(20px,80px,60px,10px)"),
                    ("clip-path", "inset(10px 30px 10px 20px)")
                ]),
                100.0,
                80.0,
                1.0,
                true
            ),
            rect(20.0, 20.0, 50.0, 40.0)
        );
    }

    #[test]
    fn clip_keeps_nothing_only_when_empty_at_every_size() {
        let keeps_nothing =
            |clip: &str| clip_keeps_nothing(&style(&[("position", "absolute"), ("clip", clip)]));
        for empty in [
            "rect(0,0,0,0)",
            "rect(1px,1px,1px,1px)",
            "rect(0 0 0 0)",
            "rect(10px,auto,10px,auto)",
            "rect(auto,0,auto,auto)",
            "rect(auto,auto,0,auto)",
            "rect(0,5px,auto,10px)",
        ] {
            assert!(keeps_nothing(empty), "{empty}");
        }
        for kept in [
            "rect(10px,40px,40px,10px)",
            "rect(auto,auto,auto,auto)",
            "rect(0,auto,auto,60px)",
            "rect(auto,auto,auto,auto",
        ] {
            assert!(!keeps_nothing(kept), "{kept}");
        }
        assert!(!clip_keeps_nothing(&style(&[("clip", "rect(0,0,0,0)")])));
    }
}

#[cfg(test)]
mod break_rule_tests {
    //! Review R4 M2 (#473): `break_rule_of` is the single parse+classify entry
    //! for every `break-*` property (before / after / inside). `avoid` and
    //! `avoid-page` MUST be distinct variants so `break-inside: avoid-page`
    //! does not forbid a column break (multicol routes `Avoid | AvoidColumn`
    //! to `break_inside_avoid=true`, never `AvoidPage`). The old parser
    //! collapsed both keywords into `BreakRule::Avoid`, forcing multicol to
    //! keep a sibling parser (`break_inside_column_avoid_of`) that
    //! re-read the raw string; this test fails on that collapsed mapping.
    use super::{break_rule_of, BreakRule, ComputedStyle};

    fn rule(prop: &str, value: &str) -> BreakRule {
        break_rule_of(
            &ComputedStyle::from_pairs(std::iter::once((prop, value))),
            prop,
        )
    }

    #[test]
    fn break_inside_avoid_and_avoid_page_are_distinct_variants() {
        // `avoid` suppresses ALL fragmentation (page + column + region;
        // CSS Fragmentation 3 §4.1), so multicol treats it as a column
        // avoid. `avoid-page` is explicitly page-only and MUST NOT
        // forbid a column break — distinct variant, not aliased.
        assert_eq!(rule("break-inside", "avoid"), BreakRule::Avoid);
        assert_ne!(
            rule("break-inside", "avoid-page"),
            BreakRule::Avoid,
            "break-inside:avoid-page must not collapse into BreakRule::Avoid \
             — multicol would then treat it as a column-break-avoid, which \
             contradicts CSS Fragmentation 3 §4.1"
        );
        assert_eq!(rule("break-inside", "avoid-column"), BreakRule::AvoidColumn);
    }

    #[test]
    fn break_before_and_after_distinguish_avoid_from_avoid_page() {
        // The same distinction holds for break-before / break-after: the
        // paginator needs `Avoid | AvoidPage` to forbid a page break, and
        // multicol reads only `Avoid | AvoidColumn` to shift a kid into
        // a fresh column. A collapsed mapping would push `avoid-page` kids
        // across column boundaries.
        assert_ne!(
            rule("break-before", "avoid-page"),
            rule("break-before", "avoid"),
            "break-before:avoid-page must be distinguishable from break-before:avoid"
        );
        assert_ne!(
            rule("break-after", "avoid-page"),
            rule("break-after", "avoid"),
            "break-after:avoid-page must be distinguishable from break-after:avoid"
        );
    }
}

#[cfg(test)]
mod direction_tests {
    use super::{align_of, ComputedStyle};
    use crate::text::Align;

    /// `text-align: start` / `end` (and the initial `start`) follow `direction`
    /// (miaskiewicz/turbo-dom#190); the physical keywords do not.
    #[test]
    fn logical_text_align_follows_direction() {
        let align =
            |pairs: &[(&str, &str)]| align_of(&ComputedStyle::from_pairs(pairs.iter().copied()));
        let rtl = ("direction", "rtl");
        assert_eq!(align(&[]), Align::Left);
        assert_eq!(align(&[rtl]), Align::Right);
        assert_eq!(align(&[("text-align", "end")]), Align::Right);
        assert_eq!(align(&[rtl, ("text-align", "end")]), Align::Left);
        assert_eq!(align(&[rtl, ("text-align", "left")]), Align::Left);
        assert_eq!(align(&[rtl, ("text-align", "-webkit-right")]), Align::Right);
    }
}

#[cfg(test)]
#[path = "value_text_tests.rs"]
mod text_run_style_tests;

#[cfg(test)]
mod clip_boundary_tests {
    use super::{
        clip_components, clip_radius_halves, clip_region, clip_region_with_inset,
        ellipse_clip_region, inset_clip_region, path_clip_spec, polygon_spec,
        rectangular_shape_clip_region, ComputedStyle, PolygonSpec,
    };

    fn style(value: &str) -> ComputedStyle {
        ComputedStyle::from_pairs([("clip-path", value)])
    }

    fn certified(value: &str) -> ComputedStyle {
        let mut result = style(value);
        result.certify_html_clip_reference();
        result
    }

    fn region(value: &str) -> Option<super::super::fragment::ClipRect> {
        clip_region_with_inset(&style(value), 100.0, 80.0, 1.0, true)
    }

    #[test]
    fn inset_three_edges_and_corner_lists_keep_css_order() {
        let clip = region("inset(10px 20px 30px round 1px 2px 3px)").unwrap();
        assert_eq!(
            (clip.x, clip.y, clip.width, clip.height),
            (20.0, 10.0, 60.0, 40.0)
        );
        let corners = clip.radii.corners().map(|corner| (corner.h, corner.v));
        assert_eq!(corners, [(1.0, 1.0), (2.0, 2.0), (3.0, 3.0), (2.0, 2.0)]);
        assert!(region("inset(0 round)").is_none());
        assert!(region("inset(0 0 0 0 0)").is_none());
        assert!(region("inset()").is_none());
    }

    #[test]
    fn rounded_inset_does_not_replace_an_independent_legacy_mask() {
        let style = ComputedStyle::from_pairs([
            ("position", "absolute"),
            ("clip", "rect(0,80px,60px,10px)"),
            ("clip-path", "inset(10px round 5px)"),
        ]);
        assert_eq!(
            clip_region_with_inset(&style, 100.0, 80.0, 1.0, true),
            clip_region(&style, 100.0, 80.0, 1.0)
        );
    }

    #[test]
    fn clip_tokenizers_bound_bytes_depth_and_nested_radius_slashes() {
        assert!(clip_components(&"0".repeat(1025)).is_none());
        let deep = format!("{}0{}", "(".repeat(65), ")".repeat(65));
        for invalid in [deep.as_str(), "((0", "0)", "0\0", "0\u{7f}", "0é"] {
            assert!(clip_components(invalid).is_none(), "{invalid:?}");
        }
        assert_eq!(
            clip_components("calc(1px + 2px)\t3px"),
            Some(vec!["calc(1px + 2px)", "3px"])
        );
        assert!(clip_radius_halves(&deep).is_none());
        assert!(clip_radius_halves("(0").is_none());
        assert!(clip_radius_halves("0)").is_none());
        assert_eq!(
            clip_radius_halves("calc(2px / 2) / 1px"),
            Some(("calc(2px / 2) ", " 1px"))
        );
    }

    #[test]
    fn basic_shapes_reject_oversized_input_and_nonfinite_geometry() {
        for name in ["inset", "rect", "xywh", "circle", "ellipse"] {
            assert!(region(&format!("{name}({})", "0".repeat(1025))).is_none());
        }
        for value in [
            "xywh(0 0 -1px 1px)",
            "xywh(0 0 1px -1px)",
            "rect(0 0 0 0 0)",
        ] {
            assert!(region(value).is_none(), "{value}");
        }
        let rect = style("rect(auto auto auto auto)");
        let full = rectangular_shape_clip_region(&rect, 100.0, 80.0, 1.0).unwrap();
        assert_eq!(
            (full.x, full.y, full.width, full.height),
            (0.0, 0.0, 100.0, 80.0)
        );
        for scale in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(rectangular_shape_clip_region(&rect, 100.0, 80.0, scale).is_none());
        }
        assert!(inset_clip_region(&style("inset(-3e38px)"), 100.0, 80.0, 1.0).is_none());
        let calculated =
            region("rect(calc(10% + 1px) calc(100% - 1px) calc(100% - 2px) calc(5% + 2px))")
                .unwrap();
        assert_eq!(
            (
                calculated.x,
                calculated.y,
                calculated.width,
                calculated.height
            ),
            (7.0, 9.0, 92.0, 69.0)
        );
    }

    #[test]
    fn ellipse_positions_and_side_radii_resolve_or_fail_closed() {
        let corner = region("ellipse(1px 2px at left top)").unwrap();
        assert_eq!(
            (corner.x, corner.y, corner.width, corner.height),
            (-1.0, -2.0, 2.0, 4.0)
        );
        let calculated =
            region("ellipse(calc(10px + 10%) calc(20px + 25%) at center center)").unwrap();
        assert_eq!(
            (
                calculated.x,
                calculated.y,
                calculated.width,
                calculated.height
            ),
            (30.0, 0.0, 40.0, 80.0)
        );
        let far = region("circle(farthest-side at right bottom)").unwrap();
        assert_eq!(
            (far.x, far.y, far.width, far.height),
            (0.0, -20.0, 200.0, 200.0)
        );
        for value in [
            "circle(1px 2px at left top)",
            "circle(1px at center)",
            "ellipse(1px 2px at)",
            "ellipse(1px 2px 3px)",
            "circle(1px at left top extra extra)",
        ] {
            assert!(region(value).is_none(), "{value}");
        }
        for (width, height) in [
            (f32::NAN, 80.0),
            (100.0, f32::INFINITY),
            (-1.0, 80.0),
            (100.0, -1.0),
        ] {
            assert!(ellipse_clip_region(&style("circle(1px)"), width, height, 1.0).is_none());
        }
        assert!(ellipse_clip_region(
            &style("circle(farthest-side at right bottom)"),
            f32::MAX,
            80.0,
            1.0
        )
        .is_none());
    }

    #[test]
    fn polygons_enforce_vertex_and_nesting_budgets() {
        let polygon = |count| format!("polygon({})", vec!["0 0"; count].join(","));
        assert_eq!(
            polygon_spec(&certified(&polygon(256)))
                .unwrap()
                .point_count(),
            256
        );
        for count in [257, 258] {
            assert!(polygon_spec(&certified(&polygon(count))).is_none());
        }
        for value in [
            "polygon(evenodd)".to_owned(),
            "polygon(nonzero)".to_owned(),
            format!("polygon({})", "0".repeat(16_385)),
            format!("polygon({}0 0{})", "(".repeat(65), ")".repeat(65)),
            "polygon((0 0,1px 0,0 1px)".to_owned(),
            "polygon(0) 0,1px 0,0 1px)".to_owned(),
        ] {
            assert!(polygon_spec(&certified(&value)).is_none(), "{value}");
        }
    }

    #[test]
    fn polygon_resolution_rejects_unavailable_or_out_of_range_coordinates() {
        let unavailable = PolygonSpec::unavailable();
        assert_eq!(
            (
                unavailable.point_count(),
                unavailable.contour_count(),
                unavailable.curve_slot_count()
            ),
            (0, 0, 0)
        );
        assert!(unavailable.resolve(100.0, 80.0, 1.0).is_none());
        let polygon = polygon_spec(&certified("polygon(0 0,100% 0,0 100%)")).unwrap();
        for (width, height, scale) in [
            (f32::NAN, 80.0, 1.0),
            (100.0, f32::INFINITY, 1.0),
            (100.0, 80.0, 0.0),
            (100.0, 80.0, -1.0),
        ] {
            assert!(polygon.resolve(width, height, scale).is_none());
        }
        let calculated =
            polygon_spec(&certified("polygon(calc(10% + 1px) 0,100% 0,0 100%)")).unwrap();
        assert_eq!(
            calculated.resolve(100.0, 80.0, 2.0).unwrap().points[0],
            [12.0, 0.0]
        );
        let far = polygon_spec(&certified("polygon(1e38px 0,0 0,0 1px)")).unwrap();
        assert!(far.resolve(100.0, 80.0, 1.0).is_none());
    }

    #[test]
    fn paths_bound_commands_flattened_vertices_and_control_coordinates() {
        assert!(path_clip_spec(&format!("\"{}\"", "M0 0".repeat(4097)), 1.0).is_none());
        let resumed = format!("\"M0 0{}ZL0 1\"", "L1 0".repeat(254));
        assert!(path_clip_spec(&resumed, 1.0).is_none());
        let flattened = format!("\"M0 0{}A50 50 0 0 1 50 50Z\"", "L0 0".repeat(200));
        assert!(path_clip_spec(&flattened, 1.0).is_none());
        for path in ["\"M1000001 0L0 0L0 1Z\"", "\"M0 0C1000001 0 0 0 0 0Z\""] {
            assert!(path_clip_spec(path, 1.0).is_none());
        }
    }

    #[test]
    fn lone_move_contours_do_not_expand_curved_fill_bounds() {
        let path = path_clip_spec("\"M99 99M0 0C0 1 1 1 1 0Z\"", 1.0).unwrap();
        let clip = path.resolve(100.0, 80.0, 1.0).unwrap();
        assert!(clip.bounds.width < 2.0 && clip.bounds.height < 2.0);
        assert_eq!(path.contour_count(), 2);
    }

    #[test]
    fn native_zoom_rejects_curves_whose_controls_exceed_geometry_budget() {
        let value = "path(\"M0 0C100 0 0 100 0 0Z\")";
        let original = certified(value);
        let enlarged = style(value).with_native_clip_context_from(&original, 1_000_000.0);
        let path = polygon_spec(&enlarged).unwrap();
        assert!(path.resolve(100.0, 80.0, 1.0).is_none());
    }
}

#[cfg(test)]
mod remaining_clip_boundary_tests {
    use super::{
        path_clip_spec, rectangular_shape_clip_region, unsupported_path_clip, ComputedStyle,
    };

    fn native(value: &str) -> ComputedStyle {
        let style = ComputedStyle::from_pairs([("clip-path", value)]);
        let mut original = style.clone();
        original.certify_html_clip_reference();
        style.with_native_clip_context_from(&original, 1.0)
    }

    #[test]
    fn path_support_requires_both_valid_grammar_and_native_reference_proof() {
        assert!(!unsupported_path_clip(&ComputedStyle::default()));
        let valid = "path(\"M0 0L1 0L0 1Z\")";
        let untrusted = ComputedStyle::from_pairs([("clip-path", valid)]);
        assert!(unsupported_path_clip(&untrusted));
        assert!(!unsupported_path_clip(&native(valid)));
        assert!(unsupported_path_clip(&native("path(\"M0 0Q\")")));
    }

    #[test]
    fn relative_curve_controls_resolve_like_the_absolute_paths() {
        for (relative, absolute) in [
            ("\"M1 1c2 0 2 2 4 2z\"", "\"M1 1C3 1 3 3 5 3Z\""),
            ("\"M1 1q2 0 4 2z\"", "\"M1 1Q3 1 5 3Z\""),
        ] {
            assert_eq!(
                path_clip_spec(relative, 1.0).unwrap(),
                path_clip_spec(absolute, 1.0).unwrap()
            );
        }
    }

    #[test]
    fn quoted_paths_reject_escapes_and_negative_arc_radii() {
        assert!(path_clip_spec("\"M0 0L1 0L0 1Z\"", 1.0).is_some());
        for invalid in [
            "\"M0 0\\L1 0Z\"",
            "\"M0 0\"L1 0Z\"",
            "\"M0 0A-50 50 0 0 1 50 50Z\"",
            "\"M0 0A50 -50 0 0 1 50 50Z\"",
        ] {
            assert!(path_clip_spec(invalid, 1.0).is_none(), "{invalid}");
        }
    }

    #[test]
    fn automatic_rectangle_edges_reject_nonfinite_reference_boxes() {
        let style = ComputedStyle::from_pairs([("clip-path", "rect(auto auto auto auto)")]);
        let finite = rectangular_shape_clip_region(&style, 100.0, 80.0, 1.0).unwrap();
        assert_eq!((finite.width, finite.height), (100.0, 80.0));
        for (width, height) in [(f32::INFINITY, 80.0), (100.0, f32::INFINITY)] {
            assert!(rectangular_shape_clip_region(&style, width, height, 1.0).is_none());
        }
    }
}

#[cfg(test)]
mod final_path_work_budget_tests {
    use super::path_clip_spec;

    #[test]
    fn repeated_close_commands_stop_at_the_path_work_budget() {
        let triangle = "M0 0L10 0L0 10Z";
        assert!(path_clip_spec(&format!("\"{triangle}{}\"", "Z".repeat(20)), 1.0).is_some());
        assert!(path_clip_spec(&format!("\"{triangle}{}\"", "Z".repeat(513)), 1.0).is_none());
    }

    #[test]
    fn arc_expansion_obeys_the_shared_polygon_vertex_budget() {
        let path = |lines: usize| format!("\"M1 0{}A50 50 0 0 1 101 0Z\"", "L1 0".repeat(lines));
        let small = path_clip_spec(&path(100), 1.0).expect("bounded arc remains supported");
        assert!(small.has_approximate_arc());
        assert!(small.resolve(200.0, 100.0, 1.0).is_some());
        assert!(path_clip_spec(&path(200), 1.0).is_none());
    }
}

#[cfg(test)]
mod complexity_stage_regression_tests {
    use super::*;

    #[test]
    fn closed_contours_reset_both_smooth_control_histories() {
        let spec = path_clip_spec("'M0 0 C0 2 2 2 2 0 Z s2 -2 4 0 t4 0'", 1.0).unwrap();
        assert_eq!(spec.contour_starts, [0, 2]);
        assert_eq!(
            spec.points,
            [
                [LengthPct::Px(0.0), LengthPct::Px(0.0)],
                [LengthPct::Px(2.0), LengthPct::Px(0.0)],
                [LengthPct::Px(0.0), LengthPct::Px(0.0)],
                [LengthPct::Px(4.0), LengthPct::Px(0.0)],
                [LengthPct::Px(8.0), LengthPct::Px(0.0)],
            ]
        );
        assert_eq!(spec.curves[2], None);
        assert_eq!(spec.curves[3].unwrap()[0], [0.0, 0.0]);
        assert_eq!(spec.curves[4].unwrap()[0], [4.0, 0.0]);
        assert!(spec.resolve(10.0, 10.0, 1.0).is_some());
    }
}

#[cfg(test)]
mod mapped_branch_controls {
    use super::*;

    #[test]
    fn arc_radii_reject_nonfinite_components_before_sampling() {
        for (rx, ry, rotation) in [
            (f64::NAN, 1.0, 0.0),
            (1.0, f64::INFINITY, 0.0),
            (1.0, 1.0, f64::NEG_INFINITY),
            (-1.0, 1.0, 0.0),
            (1.0, -1.0, 0.0),
        ] {
            assert_eq!(valid_arc_radii(rx, ry, rotation), None);
        }
        assert_eq!(valid_arc_radii(0.0, 0.0, 360.0), Some(()));
    }

    #[test]
    fn bounded_arc_radii_require_both_integral_axes() {
        for (rx, ry) in [(0.0, 1.0), (1.0, 65.0), (1.5, 1.0), (1.0, 1.5)] {
            assert!(!bounded_arc_radii(rx, ry));
        }
        assert!(bounded_arc_radii(1.0, 64.0));
    }

    #[test]
    fn bounded_arc_coordinates_reject_nonfinite_fractional_and_oversized_values() {
        for coordinate in [f64::NAN, 0.5, 513.0] {
            assert_eq!(
                bounded_arc_input((10.0, 20.0), (0.0, 0.0), 1.0, [coordinate, 0.0], [1.0, 0.0]),
                None
            );
            assert_eq!(
                bounded_arc_input((10.0, 20.0), (0.0, 0.0), 1.0, [0.0, 0.0], [1.0, coordinate]),
                None
            );
        }
        assert_eq!(
            bounded_arc_input((10.0, 20.0), (90.0, 90.0), 1.0, [-512.0, 0.0], [512.0, 0.0]),
            Some(())
        );
    }

    #[test]
    fn path_state_rejects_close_and_line_without_initial_move() {
        let mut state = PathClipState::default();
        assert_eq!(
            state.push_segment(svgtypes::PathSegment::ClosePath { abs: true }, 1.0),
            None
        );
        assert_eq!(
            state.push_segment(
                svgtypes::PathSegment::LineTo {
                    abs: true,
                    x: 1.0,
                    y: 1.0
                },
                1.0
            ),
            None
        );
        assert!(!state.started);
        assert!(state.points.is_empty());
        assert!(state.curves.is_empty());
    }

    #[test]
    fn path_endpoints_reject_nonfinite_points_without_appending_geometry() {
        for point in [[f64::NAN, 0.0], [0.0, f64::INFINITY], [1_000_001.0, 0.0]] {
            let mut state = PathClipState::default();
            assert_eq!(state.push_endpoint(true, (point, None, None, None)), None);
            assert!(!state.started);
            assert!(state.points.is_empty());
            assert!(state.curves.is_empty());
        }
    }

    #[test]
    fn path_controls_reject_nonfinite_values_without_appending_geometry() {
        for coordinate in [f64::NAN, f64::INFINITY, 1_000_001.0] {
            let mut state = PathClipState {
                started: true,
                current: [2.0, 3.0],
                ..PathClipState::default()
            };
            assert_eq!(
                state.push_endpoint(
                    false,
                    (
                        [4.0, 5.0],
                        Some([[coordinate, 0.0], [0.0, 0.0]]),
                        None,
                        None
                    )
                ),
                None
            );
            assert_eq!(state.current, [2.0, 3.0]);
            assert!(state.points.is_empty());
            assert!(state.curves.is_empty());
        }
    }

    #[test]
    fn unrecognized_path_fill_rule_does_not_consume_the_prefix() {
        let invalid = "unexpected, 'M0 0L10 0L0 10Z'";
        assert_eq!(path_clip_rule(invalid), Some((invalid, false)));
        assert!(path_clip_spec(invalid, 1.0).is_none());
        assert!(path_clip_spec("nonzero, 'M0 0L10 0L0 10Z'", 1.0).is_some());
    }

    #[test]
    fn path_command_budget_rejects_command_513_without_hitting_the_vertex_budget() {
        let data = format!("M0 0{}", "Z".repeat(511));
        let accepted = path_clip_spec(&format!("'{data}'"), 1.0).unwrap();
        assert_eq!(accepted.points.len(), 1);
        assert_eq!(accepted.contour_starts.len(), 1);
        assert!(path_clip_spec(&format!("'{data}Z'"), 1.0).is_none());
    }

    #[test]
    fn ellipse_implicit_radii_and_length_overflow_fail_closed() {
        let style = |value| ComputedStyle::from_pairs([("clip-path", value)]);
        assert!(ellipse_clip_region(&style("ellipse()"), 100.0, 80.0, 1.0).is_some());
        assert!(ellipse_clip_region(&style("circle(1px)"), 100.0, 80.0, f32::INFINITY).is_none());
        assert!(ellipse_clip_region(&style("circle(1000001px)"), 100.0, 80.0, 1.0).is_none());
        assert!(clip_length("auto", 16.0).is_none());
        assert!(inset_clip_region(&style("inset(auto)"), 100.0, 80.0, 1.0).is_none());
        assert!(ellipse_clip_region(&style("ellipse(auto auto)"), 100.0, 80.0, 1.0).is_none());
    }

    #[test]
    fn noncardinal_sweep_count_stays_within_the_full_turn_bound() {
        // acos bisects inside [0, pi]; even its extreme inputs leave a positive minor angle.
        for dot in [-1.0, 0.0, 1.0] {
            let minor = arc_acos(dot);
            assert!(minor > 0.0 && minor < std::f64::consts::PI);
            let major = std::f64::consts::TAU - minor;
            let bound = (major * 112.0 / std::f64::consts::PI).ceil() as usize + 1;
            assert!(bound <= 225);
        }
        let state = PathClipState::default();
        for (large_arc, sweep) in [(false, false), (false, true), (true, false), (true, true)] {
            let (_, _, angle, count) = state
                .noncardinal_arc_sampling((10.0, 20.0), [10.0, 5.0], (10.0, 5.0), large_arc, sweep)
                .unwrap();
            assert!(angle.abs() <= std::f64::consts::TAU);
            assert!((1..=225).contains(&count));
        }
    }
}

#[cfg(test)]
mod mapped_vertex_budget_control {
    #[test]
    fn parser_vertex_budget_rejects_vertex_257_before_the_command_budget() {
        let data = format!("M0 0{}", "L1 0".repeat(255));
        let accepted = super::path_clip_spec(&format!("'{data}'"), 1.0).unwrap();
        assert_eq!(accepted.points.len(), 256);
        assert!(super::path_clip_spec(&format!("'{data}L2 0'"), 1.0).is_none());
    }
}

#[cfg(test)]
mod sideways_geometry_tests {
    use super::*;

    #[test]
    fn sideways_lr_logical_corners_follow_inline_flow_in_each_direction() {
        for (mode, ltr, rtl) in [
            ("horizontal-tb", [0, 1, 2, 3], [1, 0, 3, 2]),
            ("vertical-rl", [1, 2, 3, 0], [2, 1, 0, 3]),
            ("vertical-lr", [0, 3, 2, 1], [3, 0, 1, 2]),
            ("sideways-lr", [3, 0, 1, 2], [0, 3, 2, 1]),
        ] {
            for (direction, expected) in [("ltr", ltr), ("rtl", rtl)] {
                let style = ComputedStyle::from_pairs([
                    ("writing-mode", mode),
                    ("direction", direction),
                    ("border-start-start-radius", "1px"),
                    ("border-start-end-radius", "2px"),
                    ("border-end-end-radius", "3px"),
                    ("border-end-start-radius", "4px"),
                ]);
                assert_eq!(logical_corners(&style), expected, "{mode}/{direction}");
                let values = corner_radius_values(&style);
                for (logical, physical) in expected.into_iter().enumerate() {
                    assert_eq!(values[physical], Some(format!("{}px", logical + 1)));
                }
            }
        }
    }
}
