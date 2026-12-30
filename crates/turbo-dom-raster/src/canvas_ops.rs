//! Shared front-end for the 2D-canvas op-log painters.
//!
//! A snapshot of a page's `<canvas>` draw calls arrives as a JSON op-log (the
//! record a fingerprint probe replays into `getContext('2d')`). Both backends —
//! the default tiny-skia [`crate::paint_canvas`] replay and the opt-in wgpu→Metal
//! [`crate::paint_canvas_gpu`] one — parse it here and share the same normalized
//! [`Op`] stream, CSS-colour/font parsing, and affine [`Matrix`], so the two agree
//! on *what* to draw and differ only in *how* the pixels are produced.

use turbo_dom_layout::text::{FontFace, FontRegistry};
use turbo_dom_layout::Rgba;

/// One normalized canvas draw/state op. Coordinates stay in canvas user space;
/// each backend folds the current [`Matrix`] in when it emits geometry. Unknown
/// ops in the log are dropped by [`parse_ops`] rather than erroring (a forward-
/// compatible probe may record state we don't paint).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Op {
    Save,
    Restore,
    Translate(f32, f32),
    Scale(f32, f32),
    Rotate(f32),
    /// `transform(a,b,c,d,e,f)`: post-multiply the current matrix.
    Transform([f32; 6]),
    /// `setTransform(a,b,c,d,e,f)`: replace the current matrix.
    SetTransform([f32; 6]),
    ResetTransform,
    FillStyle(Rgba),
    StrokeStyle(Rgba),
    FillPattern(Pattern),
    StrokePattern(Pattern),
    GlobalAlpha(f32),
    /// `font` shorthand, reduced to the pixel size, the weight and style, and the
    /// family fallback list.
    Font {
        size_px: f32,
        weight: u16,
        italic: bool,
        families: Vec<String>,
    },
    FillRect(f32, f32, f32, f32),
    StrokeRect(f32, f32, f32, f32),
    ClearRect(f32, f32, f32, f32),
    PutImageData(crate::canvas_image_data::ImageData),
    BeginPath,
    ClosePath,
    MoveTo(f32, f32),
    LineTo(f32, f32),
    Rect(f32, f32, f32, f32),
    Arc {
        x: f32,
        y: f32,
        r: f32,
        start: f32,
        end: f32,
        ccw: bool,
    },
    Fill,
    Stroke,
    FillText {
        text: String,
        x: f32,
        y: f32,
    },
    StrokeText {
        text: String,
        x: f32,
        y: f32,
    },
}

/// Bounded, immutable source pixels and pattern-space transform.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pattern {
    pub width: u32,
    pub height: u32,
    pub rgba: std::sync::Arc<[u8]>,
    pub repeat_x: bool,
    pub repeat_y: bool,
    pub smoothing: bool,
    pub transform: [f32; 6],
}

fn pattern_dimension(value: &serde_json::Value, key: &str) -> Option<u32> {
    u32::try_from(value.get(key)?.as_u64()?).ok()
}

fn pattern_dimensions(value: &serde_json::Value) -> Option<(u32, u32, usize)> {
    let width = pattern_dimension(value, "width")?;
    let height = pattern_dimension(value, "height")?;
    let len = width.checked_mul(height)?.checked_mul(4)? as usize;
    if width == 0 || height == 0 || len > 4 * 1024 * 1024 {
        return None;
    }
    Some((width, height, len))
}

fn pattern_pixels(value: &serde_json::Value, len: usize) -> Option<Vec<u8>> {
    let data = value.get("rgba")?.as_array()?;
    if data.len() != len {
        return None;
    }
    data.iter()
        .map(|n| u8::try_from(n.as_u64()?).ok())
        .collect()
}

fn pattern_repetition(value: &serde_json::Value) -> Option<(bool, bool)> {
    match value.get("repetition")?.as_str()? {
        "repeat" => Some((true, true)),
        "repeat-x" => Some((true, false)),
        "repeat-y" => Some((false, true)),
        "no-repeat" => Some((false, false)),
        _ => None,
    }
}

fn pattern_transform(value: &serde_json::Value) -> Option<[f32; 6]> {
    let matrix = value.get("transform")?.as_array()?;
    if matrix.len() != 6 {
        return None;
    }
    let mut transform = [0.0; 6];
    for (out, item) in transform.iter_mut().zip(matrix) {
        let source = item.as_f64()?;
        *out = source as f32;
        if !out.is_finite() || f64::from(*out) != source {
            return None;
        }
    }
    Some(transform)
}

fn pattern_smoothing(value: &serde_json::Value) -> Option<bool> {
    let smoothing = match value.get("smoothing") {
        None => true,
        Some(v) => v.as_bool()?,
    };
    // Replay validates the transform separately; at integer translations all
    // quality levels sample the same pixel centers.
    let quality = match value.get("smoothingQuality") {
        None => "low",
        Some(v) => v.as_str()?,
    };
    matches!(quality, "low" | "medium" | "high").then_some(smoothing)
}

fn parse_pattern(value: &serde_json::Value) -> Option<Pattern> {
    let value = value.get("__canvasPattern")?;
    let (width, height, len) = pattern_dimensions(value)?;
    let rgba = pattern_pixels(value, len)?;
    let (repeat_x, repeat_y) = pattern_repetition(value)?;
    let transform = pattern_transform(value)?;
    let smoothing = pattern_smoothing(value)?;
    Some(Pattern {
        width,
        height,
        rgba: rgba.into(),
        repeat_x,
        repeat_y,
        smoothing,
        transform,
    })
}

/// Parse the render tier's 2D-canvas op-log into a normalized [`Op`] stream. The log is the
/// JSON array the render tier serializes from `ctx._ops`: each entry is a fixed TUPLE
/// `[name, argsArray, fillStyle, strokeStyle, font, textBaseline, textAlign, globalAlpha,
/// globalCompositeOperation]` — the op name, its positional numeric/string args, and the
/// drawing state snapshotted at the call. Because the state travels ON each tuple, we emit the
/// carried `fillStyle`/`strokeStyle`/`font`/`globalAlpha` as state [`Op`]s just before the
/// geometry op, so the stateful interpreter paints each op with the state it was recorded under.
/// A non-array top level or unparseable JSON is an `Err`; malformed / unknown entries are skipped.
pub(crate) fn parse_ops(ops_json: &str) -> Result<Vec<Op>, String> {
    let root: serde_json::Value =
        serde_json::from_str(ops_json).map_err(|e| format!("canvas op-log json: {e}"))?;
    let entries = root
        .as_array()
        .ok_or_else(|| "canvas op-log: expected a JSON array".to_string())?;
    let has_pattern = entries
        .iter()
        .filter_map(serde_json::Value::as_array)
        .any(|tuple| {
            tuple
                .iter()
                .skip(2)
                .take(2)
                .any(|value| value.get("__canvasPattern").is_some())
        });
    if has_pattern {
        for tuple in entries.iter().filter_map(serde_json::Value::as_array) {
            validate_pattern_tuple(tuple)?;
        }
    }
    let mut out = Vec::with_capacity(entries.len() * 2);
    let mut pattern_bytes = 0usize;
    for e in entries {
        add_pattern_bytes(e, &mut pattern_bytes)?;
        push_tuple(e, &mut out);
    }
    Ok(out)
}

fn add_pattern_bytes(entry: &serde_json::Value, total: &mut usize) -> Result<(), String> {
    if let Some(tuple) = entry.as_array() {
        for value in tuple.iter().skip(2).take(2) {
            if value.get("__canvasPattern").is_some() {
                let pattern = parse_pattern(value).ok_or("invalid canvas pattern snapshot")?;
                *total = total
                    .checked_add(pattern.rgba.len())
                    .ok_or("canvas pattern budget exceeded")?;
                if *total > 16 * 1024 * 1024 {
                    return Err("canvas pattern budget exceeded".into());
                }
            }
        }
    }
    Ok(())
}

fn validate_pattern_alpha(tuple: &[serde_json::Value]) -> Result<(), String> {
    if let Some(alpha) = tuple.get(7).and_then(serde_json::Value::as_f64) {
        let clamped = alpha.clamp(0.0, 1.0);
        if clamped != 0.0 && clamped != 1.0 && ((clamped as f32) == 0.0 || (clamped as f32) == 1.0)
        {
            return Err("canvas pattern global alpha precision is unsupported".into());
        }
    }
    Ok(())
}

fn exact_pattern_arguments(args: &[serde_json::Value], count: usize) -> bool {
    args.len() >= count
        && args.iter().take(count).all(|value| {
            value
                .as_f64()
                .is_some_and(|number| number.is_finite() && f64::from(number as f32) == number)
        })
}

fn pattern_translation(number: f64) -> bool {
    number.fract() == 0.0 && number.abs() <= 1_048_576.0
}

fn supported_pattern_arguments(name: &str, args: &[serde_json::Value]) -> bool {
    let n = |index: usize| args[index].as_f64().unwrap();
    match name {
        "translate" => pattern_translation(n(0)) && pattern_translation(n(1)),
        "scale" => n(0) == 1.0 && n(1) == 1.0,
        "rotate" => n(0) == 0.0,
        _ => {
            identity_pattern_arguments(args)
                && pattern_translation(n(4))
                && pattern_translation(n(5))
        }
    }
}

fn identity_pattern_arguments(args: &[serde_json::Value]) -> bool {
    args[0].as_f64() == Some(1.0)
        && args[1].as_f64() == Some(0.0)
        && args[2].as_f64() == Some(0.0)
        && args[3].as_f64() == Some(1.0)
}

fn validate_pattern_tuple(tuple: &[serde_json::Value]) -> Result<(), String> {
    validate_pattern_alpha(tuple)?;
    let Some(name @ ("translate" | "scale" | "rotate" | "transform" | "setTransform")) =
        tuple.first().and_then(serde_json::Value::as_str)
    else {
        return Ok(());
    };
    let count = match name {
        "translate" | "scale" => 2,
        "rotate" => 1,
        _ => 6,
    };
    let args = tuple
        .get(1)
        .and_then(serde_json::Value::as_array)
        .ok_or("invalid pattern transform arguments")?;
    if !exact_pattern_arguments(args, count) {
        return Err("canvas pattern transform precision is unsupported".into());
    }
    if !supported_pattern_arguments(name, args) {
        return Err("canvas pattern transform is unsupported".into());
    }
    Ok(())
}

/// Translate one recorded tuple into zero or more [`Op`]s (the carried state snapshot, then the
/// geometry op). Skips a tuple with no op name or missing required args.
fn push_tuple(v: &serde_json::Value, out: &mut Vec<Op>) {
    let Some(t) = v.as_array() else { return };
    let Some(name) = t.first().and_then(serde_json::Value::as_str) else {
        return;
    };
    let args = t.get(1).and_then(serde_json::Value::as_array);
    let num = |i: usize| {
        args.and_then(|a| a.get(i))
            .and_then(serde_json::Value::as_f64)
            .map_or(0.0, |f| f as f32)
    };
    let arg_str = |i: usize| {
        args.and_then(|a| a.get(i))
            .and_then(serde_json::Value::as_str)
    };
    let arg_flag = |i: usize| {
        args.and_then(|a| a.get(i))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
    };

    if push_image_data(name, args, out) {
        return;
    }

    push_state_snapshot(t, out);

    let op = match name {
        "save" => Op::Save,
        "restore" => Op::Restore,
        "translate" => Op::Translate(num(0), num(1)),
        "scale" => Op::Scale(num(0), num(1)),
        "rotate" => Op::Rotate(num(0)),
        "transform" => Op::Transform([num(0), num(1), num(2), num(3), num(4), num(5)]),
        "setTransform" => Op::SetTransform([num(0), num(1), num(2), num(3), num(4), num(5)]),
        "resetTransform" => Op::ResetTransform,
        "fillRect" => Op::FillRect(num(0), num(1), num(2), num(3)),
        "strokeRect" => Op::StrokeRect(num(0), num(1), num(2), num(3)),
        "clearRect" => Op::ClearRect(num(0), num(1), num(2), num(3)),
        "beginPath" => Op::BeginPath,
        "closePath" => Op::ClosePath,
        "moveTo" => Op::MoveTo(num(0), num(1)),
        "lineTo" => Op::LineTo(num(0), num(1)),
        "rect" => Op::Rect(num(0), num(1), num(2), num(3)),
        "arc" => Op::Arc {
            x: num(0),
            y: num(1),
            r: num(2),
            start: num(3),
            end: num(4),
            ccw: arg_flag(5),
        },
        "fill" => Op::Fill,
        "stroke" => Op::Stroke,
        "fillText" => match arg_str(0) {
            Some(txt) => Op::FillText {
                text: txt.to_string(),
                x: num(1),
                y: num(2),
            },
            None => return,
        },
        "strokeText" => match arg_str(0) {
            Some(txt) => Op::StrokeText {
                text: txt.to_string(),
                x: num(1),
                y: num(2),
            },
            None => return,
        },
        _ => return,
    };
    out.push(op);
}

fn push_state_snapshot(t: &[serde_json::Value], out: &mut Vec<Op>) {
    // Drawing-state snapshot carried on the tuple (indices 2/3/4/7).
    if let Some(pattern) = t.get(2).and_then(parse_pattern) {
        out.push(Op::FillPattern(pattern));
    }
    if let Some(pattern) = t.get(3).and_then(parse_pattern) {
        out.push(Op::StrokePattern(pattern));
    }
    if let Some(c) = t
        .get(2)
        .and_then(serde_json::Value::as_str)
        .and_then(parse_css_color)
    {
        out.push(Op::FillStyle(c));
    }
    if let Some(c) = t
        .get(3)
        .and_then(serde_json::Value::as_str)
        .and_then(parse_css_color)
    {
        out.push(Op::StrokeStyle(c));
    }
    if let Some(f) = t.get(4).and_then(serde_json::Value::as_str) {
        let (size_px, families) = parse_font(f);
        let (weight, italic) = parse_font_style(f);
        out.push(Op::Font {
            size_px,
            weight,
            italic,
            families,
        });
    }
    if let Some(a) = t.get(7).and_then(serde_json::Value::as_f64) {
        out.push(Op::GlobalAlpha((a as f32).clamp(0.0, 1.0)));
    }
}

fn push_image_data(name: &str, args: Option<&Vec<serde_json::Value>>, out: &mut Vec<Op>) -> bool {
    if name != "putImageData" {
        return false;
    }
    if let Some(image) = args.and_then(|a| crate::canvas_image_data::ImageData::parse(a)) {
        out.push(Op::PutImageData(image));
    }
    true
}

/// Parse a canvas `fillStyle`/`strokeStyle` colour string through turbo-dom's CSS colour
/// parser ([`parse_color`](turbo_dom_layout::turbo_dom::rtdom::color::parse_color): hex,
/// every named colour, `rgb()`/`rgba()` with number or percentage channels, `hsl()`/
/// `hsla()`), each channel and the alpha rounded to a byte as a canvas stores it. `None`
/// for anything else (gradients/patterns are objects, not strings), which leaves the
/// previous style, as a canvas ignores an invalid assignment.
pub(crate) fn parse_css_color(s: &str) -> Option<Rgba> {
    let c = turbo_dom_layout::turbo_dom::rtdom::color::parse_color(s)?;
    let byte = |v: f64| v.round() as u8;
    Some(Rgba::new(
        byte(c.r),
        byte(c.g),
        byte(c.b),
        byte(c.a * 255.0),
    ))
}

/// Reduce a CSS `font` shorthand to `(size_px, families)`. We only need the pixel
/// size and the family fallback list (weight/style are not modelled by the
/// bundled face set). The first `NNpx`/`NNpt` token is the size; everything after
/// it is the comma-joined family list. Defaults to `10px sans-serif` (the canvas
/// initial font) when no size is found.
pub(crate) fn parse_font(shorthand: &str) -> (f32, Vec<String>) {
    let mut size_px = 10.0f32;
    let mut families = Vec::new();
    if let Some((size_tok, rest)) = split_font_size(shorthand) {
        size_px = size_tok;
        families = rest
            .split(',')
            .map(|f| {
                f.trim()
                    .trim_matches(|c| c == '\'' || c == '"')
                    .trim()
                    .to_string()
            })
            .filter(|f| !f.is_empty())
            .collect();
    }
    if families.is_empty() {
        families.push("sans-serif".to_string());
    }
    (size_px, families)
}

/// The `font` shorthand's weight and style: the tokens before the size. `bold` is 700, a
/// number 1..=1000 is itself, `italic`/`oblique` select the italic face; `normal` and
/// everything else (`small-caps`, stretch keywords) leave 400 upright. `bolder`/`lighter`
/// resolve against the 400 initial weight (700 / 100), as on a canvas, whose font has no
/// inherited weight.
pub(crate) fn parse_font_style(shorthand: &str) -> (u16, bool) {
    let mut weight = 400;
    let mut italic = false;
    for tok in shorthand.split_whitespace() {
        if font_size_px(tok).is_some() {
            break;
        }
        match tok {
            "bold" | "bolder" => weight = 700,
            "lighter" => weight = 100,
            "italic" | "oblique" => italic = true,
            _ => {
                if let Some(w) = tok.parse::<u16>().ok().filter(|w| (1..=1000).contains(w)) {
                    weight = w;
                }
            }
        }
    }
    (weight, italic)
}

/// Find the first `NNpx`/`NNpt` size token, returning `(px, tail_after_token)`.
fn split_font_size(shorthand: &str) -> Option<(f32, &str)> {
    // Iterate with byte offsets so the family tail is sliced from the same string;
    // `split_whitespace` collapses whitespace runs, so an index-based re-split would
    // desync on a double space (`bold  20px Arial`).
    for (start, tok) in shorthand.split_whitespace().map(|t| {
        let off = t.as_ptr() as usize - shorthand.as_ptr() as usize;
        (off, t)
    }) {
        if let Some(px) = font_size_px(tok) {
            let tail = shorthand[start + tok.len()..].trim_start();
            return Some((px, tail));
        }
    }
    None
}

/// A `NNpx` (verbatim) or `NNpt` (→px at 96/72) size token, else `None`.
fn font_size_px(tok: &str) -> Option<f32> {
    if let Some(px) = tok.strip_suffix("px") {
        return px.parse::<f32>().ok();
    }
    if let Some(pt) = tok.strip_suffix("pt") {
        return pt.parse::<f32>().ok().map(|v| v * 96.0 / 72.0);
    }
    None
}

/// A 2×3 affine matrix `[a, b, c, d, e, f]` in canvas order: a point maps as
/// `x' = a·x + c·y + e`, `y' = b·x + d·y + f`. Shared by both backends so path
/// points land in the same device pixels regardless of who paints them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Matrix(pub [f32; 6]);

impl Matrix {
    pub(crate) fn identity() -> Self {
        Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
    }

    /// Map a point through the matrix.
    pub(crate) fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }

    /// `self ∘ m`: the returned matrix applies `m` first, then `self` — canvas's
    /// `transform()`/`translate()`/… semantics (the new transform composes into
    /// the current one on the right).
    pub(crate) fn then(&self, m: [f32; 6]) -> Self {
        let [a1, b1, c1, d1, e1, f1] = self.0;
        let [a2, b2, c2, d2, e2, f2] = m;
        Matrix([
            a1 * a2 + c1 * b2,
            b1 * a2 + d1 * b2,
            a1 * c2 + c1 * d2,
            b1 * c2 + d1 * d2,
            a1 * e2 + c1 * f2 + e1,
            b1 * e2 + d1 * f2 + f1,
        ])
    }

    pub(crate) fn translate(&self, x: f32, y: f32) -> Self {
        self.then([1.0, 0.0, 0.0, 1.0, x, y])
    }

    pub(crate) fn scale(&self, x: f32, y: f32) -> Self {
        self.then([x, 0.0, 0.0, y, 0.0, 0.0])
    }

    /// A pure identity-or-translate matrix: the affine axes are the identity's, only
    /// the last column may differ. Chrome's canvas text snap applies only in this
    /// shape (anything scaled or rotated keeps its vector-trace glyphs).
    pub(crate) fn is_translate_only(&self) -> bool {
        let [a, b, c, d, _, _] = self.0;
        a == 1.0 && b == 0.0 && c == 0.0 && d == 1.0
    }

    pub(crate) fn rotate(&self, rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        self.then([c, s, -s, c, 0.0, 0.0])
    }
}

/// The bundled font registry, parsed once per process: what canvas text draws with unless
/// the caller passes its own registry (the `canvas_ops_*_with_fonts` entry points) — the default canvas
/// path never uses system fonts (deterministic/offline).
pub(crate) fn bundled_fonts() -> &'static FontRegistry {
    static BUNDLED: std::sync::LazyLock<FontRegistry> = std::sync::LazyLock::new(FontRegistry::new);
    &BUNDLED
}

/// Resolve the face in `fonts` for a canvas `font` family list, weight and style (CSS font
/// matching within the family, so 700 and 400 pick distinct faces; an `@font-face` face
/// shadows an installed one of its family). Always a face when `fonts` carries the bundled
/// set (this crate enables turbo-dom-layout's `bundled-fonts`, and `FontRegistry::select`
/// falls back to the first face when no family matches).
pub(crate) fn resolve_face(
    fonts: &FontRegistry,
    families: &[String],
    weight: u16,
    italic: bool,
) -> FontFace {
    let refs: Vec<&str> = families.iter().map(String::as_str).collect();
    fonts
        .select(&refs, weight, italic)
        .cloned()
        .expect("the registry carries the bundled faces")
}

// ---------------------------------------------------------------------------
// Shared interpreter: state machine + geometry, backend-agnostic
// ---------------------------------------------------------------------------

/// A finished subpath in **device pixels** (the current transform already folded
/// in). `closed` marks a `closePath`/rect/glyph contour, which a stroke joins end
/// to start; a fill closes every subpath implicitly.
pub(crate) struct SubPath {
    pub pts: Vec<(f32, f32)>,
    pub closed: bool,
}

/// The pixel primitives a backend must provide. The [`run`] interpreter feeds
/// each in device space with the effective colour (`globalAlpha` already folded
/// into the alpha byte), so a backend only rasterizes — it holds no canvas state.
pub(crate) trait CanvasBackend {
    /// Fill `subs` as one region with the non-zero winding rule (so glyph holes
    /// and even-odd-looking overlaps behave like `ctx.fill()`).
    fn fill(&mut self, subs: &[SubPath], color: Rgba);
    fn fill_pattern(&mut self, _subs: &[SubPath], _pattern: &Pattern, _ctm: Matrix, _alpha: f32) {}
    fn stroke_pattern(
        &mut self,
        _subs: &[SubPath],
        _pattern: &Pattern,
        _ctm: Matrix,
        _alpha: f32,
        _width: f32,
    ) {
    }
    /// Stroke `subs` with a device-space `width`.
    fn stroke(&mut self, subs: &[SubPath], color: Rgba, width: f32);
    /// Clear a (possibly transformed) quad to transparent black, replacing — not
    /// compositing — the covered pixels (`ctx.clearRect`).
    fn clear(&mut self, quad: &[(f32, f32); 4]);
    /// Replace one device pixel, including transparent pixels, without canvas state.
    /// `ImageData` clips coordinates to `bitmap_size` before calling this method.
    fn replace_pixel(&mut self, x: i64, y: i64, color: Rgba);
    /// Bitmap bounds for clipping pixel uploads before visiting source pixels.
    fn bitmap_size(&self) -> (u32, u32);
    /// Fill text. Default: trace glyph outlines (ttf-parser) into subpaths + fill. A backend may
    /// override to rasterize text through a system stack (CoreText) whose glyph hinting/AA matches a
    /// real browser's — `getImageData` over the text then reads back like Chrome.
    fn fill_text(&mut self, st: &State, text: &str, x: f32, y: f32, color: Rgba) {
        self.fill(&glyph_subpaths(st, text, x, y), color);
    }
    /// Stroke text (same default-trace path as [`fill_text`]).
    fn stroke_text(&mut self, st: &State, text: &str, x: f32, y: f32, color: Rgba, width: f32) {
        self.stroke(&glyph_subpaths(st, text, x, y), color, width);
    }
}

/// Mutable drawing state, snapshotted by `save`/restored by `restore`.
#[derive(Clone)]
pub(crate) struct State<'a> {
    /// The faces canvas text resolves its `font` against (not canvas state proper: fixed for
    /// a replay).
    pub(crate) fonts: &'a FontRegistry,
    pub(crate) ctm: Matrix,
    fill: Rgba,
    stroke: Rgba,
    fill_pattern: Option<Pattern>,
    stroke_pattern: Option<Pattern>,
    alpha: f32,
    // Strokes render at the CSS default 1px: the render tier's recorded op-log tuple carries no
    // lineWidth (it snapshots only fillStyle/strokeStyle/font/globalAlpha), so per-stroke widths
    // can't be reconstructed here. Honest limitation of the vendored recorder, not a bug to fake.
    line_width: f32,
    pub(crate) font_px: f32,
    pub(crate) font_families: Vec<String>,
    pub(crate) font_weight: u16,
    pub(crate) font_italic: bool,
}

impl Default for State<'static> {
    fn default() -> Self {
        State::new(bundled_fonts())
    }
}

impl<'a> State<'a> {
    /// The current transform is identity+translate: canvas text's subpixel pen snap
    /// applies only here (any scale/rotation stays on the vector trace, same as the
    /// Chrome glyph raster's own snap guard in [`crate::glyph_raster::canvas_pen_transform`]).
    pub(crate) fn ctm_is_translate(&self) -> bool {
        self.ctm.is_translate_only()
    }

    /// The canvas 2D initial state, drawing text with `fonts`.
    pub(crate) fn new(fonts: &'a FontRegistry) -> Self {
        // Canvas 2D initial state: black fill/stroke, 1px lines, `10px sans-serif`.
        State {
            fonts,
            ctm: Matrix::identity(),
            fill: Rgba::BLACK,
            stroke: Rgba::BLACK,
            fill_pattern: None,
            stroke_pattern: None,
            alpha: 1.0,
            line_width: 1.0,
            font_px: 10.0,
            font_families: vec!["sans-serif".to_string()],
            font_weight: 400,
            font_italic: false,
        }
    }
}

/// Replay a normalized [`Op`] stream against `backend`, tracking the full canvas
/// 2D state (transform stack, styles, current path) and emitting device-space
/// geometry, with canvas text resolved against `fonts`. Never panics: unpaintable ops are
/// simply no-ops.
pub(crate) fn run(ops: &[Op], backend: &mut dyn CanvasBackend, fonts: &FontRegistry) {
    let mut st = State::new(fonts);
    let mut stack: Vec<State> = Vec::new();
    let mut path: Vec<SubPath> = Vec::new();

    for op in ops {
        match op {
            Op::Save => stack.push(st.clone()),
            Op::Restore => {
                if let Some(prev) = stack.pop() {
                    st = prev;
                }
            }
            Op::Translate(x, y) => st.ctm = st.ctm.translate(*x, *y),
            Op::Scale(x, y) => st.ctm = st.ctm.scale(*x, *y),
            Op::Rotate(a) => st.ctm = st.ctm.rotate(*a),
            Op::Transform(m) => st.ctm = st.ctm.then(*m),
            Op::SetTransform(m) => st.ctm = Matrix(*m),
            Op::ResetTransform => st.ctm = Matrix::identity(),
            Op::FillStyle(c) => {
                st.fill = *c;
                st.fill_pattern = None;
            }
            Op::StrokeStyle(c) => {
                st.stroke = *c;
                st.stroke_pattern = None;
            }
            Op::FillPattern(p) => st.fill_pattern = Some(p.clone()),
            Op::StrokePattern(p) => st.stroke_pattern = Some(p.clone()),
            Op::GlobalAlpha(a) => st.alpha = *a,
            Op::Font {
                size_px,
                weight,
                italic,
                families,
            } => {
                st.font_px = *size_px;
                st.font_weight = *weight;
                st.font_italic = *italic;
                st.font_families.clone_from(families);
            }
            Op::FillRect(x, y, w, h) => {
                let sub = [rect_subpath(&st.ctm, *x, *y, *w, *h)];
                fill_subpaths(&st, backend, &sub);
            }
            Op::StrokeRect(x, y, w, h) => {
                let sub = [rect_subpath(&st.ctm, *x, *y, *w, *h)];
                let width = device_line_width(&st.ctm, st.line_width);
                stroke_subpaths(&st, backend, &sub, width);
            }
            Op::ClearRect(x, y, w, h) => backend.clear(&rect_corners(&st.ctm, *x, *y, *w, *h)),
            Op::PutImageData(image) => image.paint(backend),
            Op::BeginPath => path.clear(),
            Op::ClosePath => {
                if let Some(last) = path.last_mut() {
                    last.closed = true;
                }
            }
            Op::MoveTo(x, y) => path.push(SubPath {
                pts: vec![st.ctm.apply(*x, *y)],
                closed: false,
            }),
            Op::LineTo(x, y) => append_point(&mut path, st.ctm.apply(*x, *y)),
            Op::Rect(x, y, w, h) => path.push(rect_subpath(&st.ctm, *x, *y, *w, *h)),
            Op::Arc {
                x,
                y,
                r,
                start,
                end,
                ccw,
            } => arc_into(&mut path, &st.ctm, *x, *y, *r, *start, *end, *ccw),
            Op::Fill => {
                if let Some(p) = &st.fill_pattern {
                    backend.fill_pattern(&path, p, st.ctm, st.alpha);
                } else {
                    backend.fill(&path, alpha_mul(st.fill, st.alpha));
                }
            }
            Op::Stroke => {
                let width = device_line_width(&st.ctm, st.line_width);
                if let Some(p) = &st.stroke_pattern {
                    backend.stroke_pattern(&path, p, st.ctm, st.alpha, width);
                } else {
                    backend.stroke(&path, alpha_mul(st.stroke, st.alpha), width);
                }
            }
            Op::FillText { text, x, y } => {
                if let Some(p) = &st.fill_pattern {
                    backend.fill_pattern(&glyph_subpaths(&st, text, *x, *y), p, st.ctm, st.alpha);
                } else {
                    backend.fill_text(&st, text, *x, *y, alpha_mul(st.fill, st.alpha));
                }
            }
            Op::StrokeText { text, x, y } => {
                let width = device_line_width(&st.ctm, st.line_width);
                if let Some(p) = &st.stroke_pattern {
                    backend.stroke_pattern(
                        &glyph_subpaths(&st, text, *x, *y),
                        p,
                        st.ctm,
                        st.alpha,
                        width,
                    );
                } else {
                    backend.stroke_text(&st, text, *x, *y, alpha_mul(st.stroke, st.alpha), width);
                }
            }
        }
    }
}

fn fill_subpaths(st: &State<'_>, backend: &mut dyn CanvasBackend, subs: &[SubPath]) {
    if let Some(p) = &st.fill_pattern {
        backend.fill_pattern(subs, p, st.ctm, st.alpha);
    } else {
        backend.fill(subs, alpha_mul(st.fill, st.alpha));
    }
}

fn stroke_subpaths(st: &State<'_>, backend: &mut dyn CanvasBackend, subs: &[SubPath], width: f32) {
    if let Some(p) = &st.stroke_pattern {
        backend.stroke_pattern(subs, p, st.ctm, st.alpha, width);
    } else {
        backend.stroke(subs, alpha_mul(st.stroke, st.alpha), width);
    }
}

/// Fold `globalAlpha` into a colour's alpha byte.
fn alpha_mul(c: Rgba, alpha: f32) -> Rgba {
    Rgba::new(
        c.r,
        c.g,
        c.b,
        (f32::from(c.a) * alpha.clamp(0.0, 1.0)).round() as u8,
    )
}

/// Line widths scale by the transform; approximate with the matrix's area scale
/// (√|det|), which is exact for uniform scales and reasonable for the rest.
fn device_line_width(m: &Matrix, w: f32) -> f32 {
    let [a, b, c, d, ..] = m.0;
    let det = (a * d - b * c).abs().sqrt();
    (w * if det > 0.0 { det } else { 1.0 }).max(0.0)
}

/// The four device-space corners of a canvas-space rect (a parallelogram under a
/// skew/rotate transform).
fn rect_corners(m: &Matrix, x: f32, y: f32, w: f32, h: f32) -> [(f32, f32); 4] {
    [
        m.apply(x, y),
        m.apply(x + w, y),
        m.apply(x + w, y + h),
        m.apply(x, y + h),
    ]
}

/// A closed subpath for a rect.
fn rect_subpath(m: &Matrix, x: f32, y: f32, w: f32, h: f32) -> SubPath {
    SubPath {
        pts: rect_corners(m, x, y, w, h).to_vec(),
        closed: true,
    }
}

/// Append a device point to the open current subpath. On an empty path a bare `lineTo`
/// acts as `moveTo`; after a closed subpath (`closePath`, `rect`) the new subpath starts at
/// the closed one's first point, as canvas's `closePath` leaves the current point there.
fn append_point(path: &mut Vec<SubPath>, p: (f32, f32)) {
    match path.last_mut() {
        Some(last) if !last.closed => last.pts.push(p),
        Some(last) => {
            let start = last.pts[0];
            path.push(SubPath {
                pts: vec![start, p],
                closed: false,
            });
        }
        None => path.push(SubPath {
            pts: vec![p],
            closed: false,
        }),
    }
}

/// Flatten a canvas `arc` into line segments (in user space, then transformed) and
/// append them to the current subpath, connecting from the current point.
#[allow(clippy::too_many_arguments)] // arc params + the transform
fn arc_into(
    path: &mut Vec<SubPath>,
    m: &Matrix,
    x: f32,
    y: f32,
    r: f32,
    start: f32,
    end: f32,
    ccw: bool,
) {
    if r <= 0.0 {
        return;
    }
    // Normalize the sweep the way canvas does: CW extends the end forward, CCW back.
    let a0 = start;
    let mut a1 = end;
    let tau = std::f32::consts::TAU;
    if ccw {
        while a1 > a0 {
            a1 -= tau;
        }
    } else {
        while a1 < a0 {
            a1 += tau;
        }
    }
    // Canvas clamps the drawn sweep to a single full turn — an end angle > 2π from start does not
    // overdraw multiple laps. Clamp the endpoint (not just the segment count) so the interpolation
    // below spans at most 2π.
    let dir = if a1 >= a0 { 1.0 } else { -1.0 };
    let sweep = (a1 - a0).abs().min(tau);
    a1 = a0 + dir * sweep;
    let segs = ((sweep / tau) * 64.0).ceil().max(6.0) as usize;
    // Sample a0 → a1 in `segs` steps. The first point connects from the current
    // point (canvas draws a line to the arc's start); `append_point` handles that.
    for i in 0..=segs {
        let ang = a0 + (a1 - a0) * (i as f32 / segs as f32);
        append_point(path, m.apply(x + r * ang.cos(), y + r * ang.sin()));
    }
}

/// Shape `text` with the state's font (a face of `st.fonts`; see [`resolve_face`]) and trace
/// each glyph's outline into device-space subpaths (flattened) at baseline `(x, y)`.
/// Empty when no glyph has an outline (spaces, an empty string).
pub(crate) fn glyph_subpaths(st: &State, text: &str, x: f32, y: f32) -> Vec<SubPath> {
    let face = resolve_face(st.fonts, &st.font_families, st.font_weight, st.font_italic);
    // Non-zero: `ttf-parser` rejects a `head` whose units-per-em is outside 16..=16384.
    let scale = st.font_px / f32::from(face.units_per_em());
    let ttf = crate::glyph::outline_face(&face);
    let mut sink = FlattenSink {
        ctm: st.ctm,
        subs: Vec::new(),
        cur: Vec::new(),
    };
    // Blink's canvas pen: word by word (a space is a word of its own, so no kerning pair
    // crosses it) with 16.16 glyph advances, exactly the `measureText` width.
    let mut pen_x = f64::from(x);
    for word in canvas_words(text) {
        let glyphs = face.shape(word);
        let advances = face.blink_advances(&glyphs, st.font_px, 1.0);
        for (g, advance) in glyphs.iter().zip(advances) {
            let pen = crate::glyph::Pen {
                origin_x: pen_x as f32 + g.x_offset as f32 * scale,
                baseline_y: y - g.y_offset as f32 * scale,
                scale,
            };
            crate::glyph::trace_glyph(&ttf, g.glyph_id, pen, &mut sink);
            sink.flush();
            pen_x += advance;
        }
    }
    sink.subs
}

/// The words Blink's canvas shapes separately: each run between spaces, and each U+0020.
pub(crate) fn canvas_words(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive(' ')
        .flat_map(|word| match word.strip_suffix(' ') {
            Some(head) => [head, " "],
            None => [word, ""],
        })
        .filter(|word| !word.is_empty())
}

/// A [`crate::glyph::Tracer`] that flattens each glyph contour to a polyline and
/// applies the current transform, yielding [`SubPath`]s. Beziers are subdivided
/// into a fixed number of steps — the fidelity limit both backends share.
struct FlattenSink {
    ctm: Matrix,
    subs: Vec<SubPath>,
    cur: Vec<(f32, f32)>,
}

/// Line segments a quadratic/cubic curve is flattened into (text is small, so a
/// modest count is visually clean while keeping tessellation cheap).
const CURVE_STEPS: usize = 8;

impl FlattenSink {
    /// Emit the accumulated contour (if any) as a closed subpath.
    fn flush(&mut self) {
        if self.cur.len() >= 2 {
            self.subs.push(SubPath {
                pts: std::mem::take(&mut self.cur),
                closed: true,
            });
        } else {
            self.cur.clear();
        }
    }
    fn push(&mut self, x: f32, y: f32) {
        self.cur.push(self.ctm.apply(x, y));
    }
}

impl crate::glyph::Tracer for FlattenSink {
    fn move_to(&mut self, x: f32, y: f32) {
        // A new contour begins: emit the previous one, then start fresh.
        self.flush();
        self.push(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.push(x, y);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (x0, y0) = last_local(&self.cur, self.ctm, (x, y));
        for i in 1..=CURVE_STEPS {
            let t = i as f32 / CURVE_STEPS as f32;
            let mt = 1.0 - t;
            let px = mt * mt * x0 + 2.0 * mt * t * cx + t * t * x;
            let py = mt * mt * y0 + 2.0 * mt * t * cy + t * t * y;
            self.push(px, py);
        }
    }
    fn cubic_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) {
        let (x0, y0) = last_local(&self.cur, self.ctm, (x, y));
        for i in 1..=CURVE_STEPS {
            let t = i as f32 / CURVE_STEPS as f32;
            let mt = 1.0 - t;
            let px = mt * mt * mt * x0
                + 3.0 * mt * mt * t * c1x
                + 3.0 * mt * t * t * c2x
                + t * t * t * x;
            let py = mt * mt * mt * y0
                + 3.0 * mt * mt * t * c1y
                + 3.0 * mt * t * t * c2y
                + t * t * t * y;
            self.push(px, py);
        }
    }
    fn close(&mut self) {
        self.flush();
    }
}

/// Recover the curve's start point in **local** (pre-transform) space from the
/// last device point — invert the matrix. Falls back to the curve end if the
/// matrix is singular (degenerate; the segment then collapses harmlessly).
fn last_local(cur: &[(f32, f32)], m: Matrix, fallback: (f32, f32)) -> (f32, f32) {
    let Some(&(dx, dy)) = cur.last() else {
        return fallback;
    };
    let [a, b, c, d, e, f] = m.0;
    let det = a * d - b * c;
    if det.abs() < 1e-9 {
        return fallback;
    }
    let (px, py) = (dx - e, dy - f);
    ((d * px - c * py) / det, (a * py - b * px) / det)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> serde_json::Value {
        serde_json::json!({"__canvasPattern":{"width":1,"height":1,"rgba":[255,0,0,255],"repetition":"repeat","transform":[1,0,0,1,0,0]}})
    }

    #[test]
    fn backend_without_pattern_support_does_not_replace_patterns_with_solid_ink() {
        #[derive(Default)]
        struct SolidOnly(usize);
        impl CanvasBackend for SolidOnly {
            fn fill(&mut self, _: &[SubPath], _: Rgba) {
                self.0 += 1;
            }
            fn stroke(&mut self, _: &[SubPath], _: Rgba, _: f32) {
                self.0 += 1;
            }
            fn clear(&mut self, _: &[(f32, f32); 4]) {}
            fn replace_pixel(&mut self, _: i64, _: i64, _: Rgba) {}
            fn bitmap_size(&self) -> (u32, u32) {
                (16, 16)
            }
        }
        let pattern = parse_pattern(&snapshot()).unwrap();
        let mut backend = SolidOnly::default();
        run(
            &[
                Op::FillPattern(pattern.clone()),
                Op::StrokePattern(pattern),
                Op::FillRect(0.0, 0.0, 2.0, 2.0),
                Op::StrokeRect(0.0, 0.0, 2.0, 2.0),
            ],
            &mut backend,
            bundled_fonts(),
        );
        assert_eq!(
            backend.0, 0,
            "unsupported patterns must not become solid draws"
        );
        run(
            &[
                Op::FillStyle(Rgba::new(0, 0, 0, 255)),
                Op::FillRect(0.0, 0.0, 2.0, 2.0),
            ],
            &mut backend,
            bundled_fonts(),
        );
        assert_eq!(backend.0, 1);
    }

    #[test]
    fn pattern_transform_arguments_reject_missing_components_and_shear() {
        for (name, args) in [
            ("translate", serde_json::json!([1])),
            ("scale", serde_json::json!([1, 2])),
            ("scale", serde_json::json!([2, 1])),
            ("transform", serde_json::json!([1, 1, 0, 1, 0, 0])),
            ("setTransform", serde_json::json!([1, 0, 1, 1, 0, 0])),
            ("transform", serde_json::json!([1, 0, 0, 1, 0])),
        ] {
            let log = serde_json::json!([[name, args], ["fillRect", [0, 0, 1, 1], snapshot()]]);
            let error = parse_ops(&log.to_string()).unwrap_err();
            assert!(error.contains("pattern transform"), "{name}: {error}");
        }
    }

    #[test]
    fn json_pattern_numeric_domain_excludes_nonfinite_values() {
        // Number's safe constructors/parser cannot supply a nonfinite f64 to
        // exact_pattern_arguments. Its finite=false arm is unreachable here.
        for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(serde_json::Number::from_f64(number).is_none());
        }
        assert!(serde_json::from_str::<serde_json::Value>("[1e400]").is_err());
        assert!(!exact_pattern_arguments(&[serde_json::Value::Null], 1));
        assert!(exact_pattern_arguments(&[serde_json::json!(1.0)], 1));
    }

    #[test]
    fn pattern_snapshot_rejects_bad_dimensions_repetition_matrix_and_quality() {
        for (field, value) in [
            ("width", serde_json::json!(0)),
            ("height", serde_json::json!(0)),
            ("repetition", serde_json::json!("bad")),
            ("transform", serde_json::json!([1, 0, 0, 1, 0])),
            ("smoothingQuality", serde_json::json!("ultra")),
        ] {
            let mut value_copy = snapshot();
            value_copy["__canvasPattern"][field] = value;
            assert!(parse_pattern(&value_copy).is_none(), "{field}");
            assert!(parse_ops(
                &serde_json::json!([["fillRect", [0, 0, 1, 1], value_copy]]).to_string()
            )
            .is_err());
        }
    }

    #[test]
    fn pattern_transform_log_accepts_only_identity_and_integer_translation() {
        for (name, args) in [
            ("scale", serde_json::json!([1, 1])),
            ("rotate", serde_json::json!([0])),
            ("transform", serde_json::json!([1, 0, 0, 1, 2, -3])),
            ("setTransform", serde_json::json!([1, 0, 0, 1, -2, 3])),
        ] {
            let log = serde_json::json!([[name, args], ["fillRect", [0, 0, 1, 1], snapshot()]]);
            let ops = parse_ops(&log.to_string()).unwrap();
            assert!(matches!(ops.last(), Some(Op::FillRect(..))));
        }
        for args in [
            serde_json::json!([2, 0, 0, 1, 0, 0]),
            serde_json::json!([1, 0, 0, 1, 0.5, 0]),
        ] {
            let log =
                serde_json::json!([["transform", args], ["fillRect", [0, 0, 1, 1], snapshot()]]);
            assert_eq!(
                parse_ops(&log.to_string()).unwrap_err(),
                "canvas pattern transform is unsupported"
            );
        }
    }

    #[test]
    fn stroke_snapshot_keeps_its_pattern_before_the_draw() {
        let value = snapshot();
        let pattern = parse_pattern(&value).unwrap();
        let log = serde_json::json!([["strokeRect", [1, 2, 3, 4], null, value]]);
        assert_eq!(
            parse_ops(&log.to_string()).unwrap(),
            [
                Op::StrokePattern(pattern),
                Op::StrokeRect(1.0, 2.0, 3.0, 4.0)
            ]
        );
    }

    #[test]
    fn pattern_log_bounds_total_decoded_pixel_storage() {
        let mut pattern = snapshot();
        pattern["__canvasPattern"]["width"] = serde_json::json!(1024);
        pattern["__canvasPattern"]["height"] = serde_json::json!(1024);
        pattern["__canvasPattern"]["rgba"] = serde_json::json!(vec![255u8; 4 * 1024 * 1024]);
        let tuple = serde_json::json!(["fillRect", [0, 0, 1, 1], pattern]);
        let log = serde_json::Value::Array(vec![tuple; 5]);
        assert_eq!(
            parse_ops(&log.to_string()).unwrap_err(),
            "canvas pattern budget exceeded"
        );
    }

    #[test]
    fn rgba_accepts_fractional_and_percentage_alpha() {
        // 0..1 fractional alpha.
        let c = parse_css_color("rgba(10, 20, 30, 0.5)").unwrap();
        assert_eq!((c.r, c.g, c.b), (10, 20, 30));
        assert_eq!(c.a, 128); // round(0.5 * 255)
                              // CSS4 percentage alpha — must map N% → N/100, not reject.
        let p = parse_css_color("rgba(10, 20, 30, 50%)").unwrap();
        assert_eq!(p.a, 128);
        // Space/slash CSS4 form: `rgb(r g b / a)`.
        let s = parse_css_color("rgb(10 20 30 / 50%)").unwrap();
        assert_eq!((s.r, s.g, s.b, s.a), (10, 20, 30, 128));
        let s2 = parse_css_color("rgb(10 20 30 / 0.25)").unwrap();
        assert_eq!(s2.a, 64);
    }

    /// One tuple with no carried state (only the name and args).
    fn bare(name: &str, args: &str) -> String {
        format!(r#"["{name}",{args}]"#)
    }

    #[test]
    fn tuples_without_a_name_or_a_text_argument_are_skipped() {
        let log = format!(
            "[[1,[2]],[],{},{},{},{},{}]",
            bare("fillText", "[3,1,2]"),
            bare("strokeText", "[]"),
            bare("fillText", r#"["hi",1,2]"#),
            bare("strokeText", r#"["yo",3]"#),
            bare("arc", "[1,2,3,0,1,true]"),
        );
        assert_eq!(
            parse_ops(&log).unwrap(),
            [
                Op::FillText {
                    text: "hi".into(),
                    x: 1.0,
                    y: 2.0
                },
                Op::StrokeText {
                    text: "yo".into(),
                    x: 3.0,
                    y: 0.0
                },
                Op::Arc {
                    x: 1.0,
                    y: 2.0,
                    r: 3.0,
                    start: 0.0,
                    end: 1.0,
                    ccw: true
                },
            ]
        );
    }

    #[test]
    fn carried_state_becomes_state_ops_before_the_op() {
        let ops = parse_ops(r##"[["save",[],"#00f","bogus","bold 12px Arial",null,null,0.25]]"##)
            .unwrap();
        assert_eq!(
            ops,
            [
                Op::FillStyle(Rgba::new(0, 0, 255, 255)),
                Op::Font {
                    size_px: 12.0,
                    weight: 700,
                    italic: false,
                    families: vec!["Arial".into()]
                },
                Op::GlobalAlpha(0.25),
                Op::Save,
            ],
            "an unparseable strokeStyle carries no state"
        );
        let clamped = parse_ops(r#"[["restore",[],null,null,null,null,null,7]]"#).unwrap();
        assert_eq!(clamped, [Op::GlobalAlpha(1.0), Op::Restore]);
    }

    #[test]
    fn font_shorthand_weight_and_style_precede_the_size() {
        assert_eq!(parse_font_style("16px Inter"), (400, false));
        assert_eq!(parse_font_style("italic bold 16px Inter"), (700, true));
        assert_eq!(parse_font_style("oblique bolder 16px Inter"), (700, true));
        assert_eq!(parse_font_style("lighter 16px Inter"), (100, false));
        assert_eq!(parse_font_style("normal 650 12pt serif"), (650, false));
        // Out-of-range numbers are not weights; tokens after the size are family names.
        assert_eq!(parse_font_style("0 1001 16px bold"), (400, false));
        assert_eq!(parse_font_style("bold"), (700, false));
        // The weight picks the face: Inter Bold is wider than Inter Regular.
        let regular = resolve_face(bundled_fonts(), &["Inter".to_string()], 400, false);
        let bold = resolve_face(bundled_fonts(), &["Inter".to_string()], 700, false);
        assert_eq!((regular.weight(), bold.weight()), (400, 700));
        assert!(resolve_face(bundled_fonts(), &["Inter".to_string()], 400, true).is_italic());
    }

    #[test]
    fn font_shorthand_defaults_without_a_size_or_family() {
        let sans = vec!["sans-serif".to_string()];
        assert_eq!(
            parse_font("bold Arial"),
            (10.0, sans.clone()),
            "no size token"
        );
        assert_eq!(parse_font("14px"), (14.0, sans.clone()), "no family");
        assert_eq!(parse_font("xpx 9px , ''"), (9.0, sans.clone()));
        assert_eq!(parse_font(""), (10.0, sans));
    }

    #[test]
    fn curves_with_no_current_point_start_at_their_end_point() {
        // A glyph contour always opens with `move_to`; a curve without one starts at its
        // own end point, so the flattened segment begins (t = 1/8) between it and the
        // control point.
        let mut sink = FlattenSink {
            ctm: Matrix::identity(),
            subs: Vec::new(),
            cur: Vec::new(),
        };
        crate::glyph::Tracer::quad_to(&mut sink, 8.0, 0.0, 0.0, 0.0);
        let t = 1.0 / CURVE_STEPS as f32;
        assert_eq!(sink.cur[0], (2.0 * (1.0 - t) * t * 8.0, 0.0));
        assert_eq!(sink.cur.last(), Some(&(0.0, 0.0)));
        crate::glyph::Tracer::close(&mut sink);
        crate::glyph::Tracer::cubic_to(&mut sink, 0.0, 8.0, 0.0, 8.0, 0.0, 0.0);
        assert_eq!(sink.cur.len(), CURVE_STEPS);
        assert_eq!(sink.cur.last(), Some(&(0.0, 0.0)));
        assert_eq!(sink.subs.len(), 1, "the closed quad");
    }

    /// Glyph subpaths of `text` at 20px `family` under `ctm`.
    fn glyphs(text: &str, family: &str, ctm: Matrix) -> Vec<SubPath> {
        let st = State {
            ctm,
            font_px: 20.0,
            font_families: vec![family.to_string()],
            ..State::default()
        };
        glyph_subpaths(&st, text, 2.0, 20.0)
    }

    #[test]
    fn glyph_subpaths_trace_quadratic_and_cubic_faces_into_the_canvas() {
        for family in ["serif", "sans-serif", "no such family"] {
            let subs = glyphs("Ag", family, Matrix::identity());
            assert!(subs.len() >= 2, "{family}: a contour per glyph at least");
            let pts = subs.iter().flat_map(|s| &s.pts);
            assert!(
                pts.clone()
                    .all(|&(x, y)| (0.0..40.0).contains(&x) && (0.0..=26.0).contains(&y)),
                "{family}: inside the 20px run at baseline 20"
            );
            assert!(subs.iter().all(|s| s.closed), "{family}");
        }
        // Under a translation the same outlines move; spaces trace nothing.
        let at = glyphs("A", "serif", Matrix::identity());
        let moved = glyphs("A", "serif", Matrix::identity().translate(10.0, 0.0));
        assert_eq!(moved[0].pts[0], (at[0].pts[0].0 + 10.0, at[0].pts[0].1));
        assert!(glyphs("  ", "serif", Matrix::identity()).is_empty());
        assert!(glyphs("", "serif", Matrix::identity()).is_empty());
    }

    #[test]
    fn a_singular_transform_collapses_text_onto_a_line() {
        // `scale(0, 1)`: every outline point lands on x = 0 (a curve's start, unrecoverable
        // through the singular matrix, falls back to its end point).
        for family in ["serif", "sans-serif"] {
            let subs = glyphs("Ag", family, Matrix::identity().scale(0.0, 1.0));
            assert!(!subs.is_empty(), "{family}");
            assert!(
                subs.iter().flat_map(|s| &s.pts).all(|&(x, _)| x == 0.0),
                "{family}"
            );
        }
    }

    fn sink(ctm: Matrix) -> FlattenSink {
        FlattenSink {
            ctm,
            subs: Vec::new(),
            cur: Vec::new(),
        }
    }

    fn close_to(a: &[(f32, f32)], b: &[(f32, f32)]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(p, q)| (p.0 - q.0).abs() < 1e-3 && (p.1 - q.1).abs() < 1e-3)
    }

    #[test]
    fn flattened_contours_split_at_each_move_and_close() {
        use crate::glyph::Tracer;
        let mut s = sink(Matrix::identity().translate(10.0, 0.0));
        s.move_to(1.0, 2.0);
        s.line_to(3.0, 4.0);
        s.move_to(5.0, 6.0); // ends the first contour
        s.line_to(7.0, 8.0);
        s.close();
        s.move_to(9.0, 9.0); // a lone point is no contour
        s.close();
        s.close();
        assert_eq!(s.subs.len(), 2);
        assert_eq!(s.subs[0].pts, [(11.0, 2.0), (13.0, 4.0)]);
        assert_eq!(s.subs[1].pts, [(15.0, 6.0), (17.0, 8.0)]);
        assert!(s.subs.iter().all(|sp| sp.closed));
        assert_eq!(s.cur.len(), 0);
    }

    /// The curve samples a sink emits under `ctm` for a curve drawn from local `start`.
    fn bezier_samples(ctm: Matrix, curve: impl Fn(f32) -> (f32, f32)) -> Vec<(f32, f32)> {
        (1..=CURVE_STEPS)
            .map(|i| {
                let (x, y) = curve(i as f32 / CURVE_STEPS as f32);
                ctm.apply(x, y)
            })
            .collect()
    }

    #[test]
    fn curves_flatten_to_eight_exact_samples_through_the_transform() {
        use crate::glyph::Tracer;
        // A general (invertible) matrix: the curve's start comes back out of device space.
        for ctm in [Matrix::identity(), Matrix([2.0, 1.0, 1.0, 3.0, 5.0, 7.0])] {
            let mut q = sink(ctm);
            q.move_to(0.0, 0.0);
            q.quad_to(8.0, 8.0, 16.0, 0.0);
            let want = bezier_samples(ctm, |t| (16.0 * t, 16.0 * t * (1.0 - t)));
            assert!(close_to(&q.cur[1..], &want), "quad {ctm:?}: {:?}", q.cur);
            let mut c = sink(ctm);
            c.move_to(0.0, 0.0);
            c.cubic_to(0.0, 8.0, 8.0, 8.0, 8.0, 0.0);
            let want = bezier_samples(ctm, |t| {
                let m = 1.0 - t;
                (
                    3.0 * m * t * t * 8.0 + t * t * t * 8.0,
                    3.0 * m * m * t * 8.0 + 3.0 * m * t * t * 8.0,
                )
            });
            assert!(close_to(&c.cur[1..], &want), "cubic {ctm:?}: {:?}", c.cur);
            // An asymmetric cubic: every control point weighs in.
            let mut a = sink(ctm);
            a.move_to(1.0, 2.0);
            a.cubic_to(4.0, 9.0, 10.0, -3.0, 12.0, 5.0);
            let want = bezier_samples(ctm, |t| {
                let m = 1.0 - t;
                let b = |p0: f32, p1: f32, p2: f32, p3: f32| {
                    m * m * m * p0 + 3.0 * m * m * t * p1 + 3.0 * m * t * t * p2 + t * t * t * p3
                };
                (b(1.0, 4.0, 10.0, 12.0), b(2.0, 9.0, -3.0, 5.0))
            });
            assert!(close_to(&a.cur[1..], &want), "asym {ctm:?}: {:?}", a.cur);
        }
    }

    #[test]
    fn a_curve_start_is_recovered_through_the_inverse_transform() {
        let m = Matrix([2.0, 1.0, 1.0, 3.0, 5.0, 7.0]);
        for local in [(0.0, 0.0), (3.0, -2.0), (-1.5, 4.25)] {
            let got = last_local(&[(0.0, 0.0), m.apply(local.0, local.1)], m, (99.0, 99.0));
            assert!(close_to(&[got], &[local]), "{local:?}: {got:?}");
        }
        // Without a point, or through a singular matrix, the fallback stands.
        assert_eq!(last_local(&[], m, (1.0, 2.0)), (1.0, 2.0));
        let singular = Matrix([1.0, 2.0, 2.0, 4.0, 0.0, 0.0]);
        assert_eq!(last_local(&[(3.0, 3.0)], singular, (1.0, 2.0)), (1.0, 2.0));
        // A determinant of exactly 1e-9 is still inverted; below it is singular.
        let tiny = Matrix([1e-9, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let got = last_local(&[(5e-9, 7.0)], tiny, (0.0, 0.0));
        assert!((got.0 - 5.0).abs() < 1e-3 && got.1 == 7.0, "{got:?}");
        let tinier = Matrix([1e-10, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(last_local(&[(5e-9, 7.0)], tinier, (8.0, 9.0)), (8.0, 9.0));
    }

    #[test]
    fn matrices_compose_the_canvas_way() {
        let m = Matrix([1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(m.apply(1.0, 1.0), (9.0, 12.0));
        assert_eq!(m.apply(-2.0, 0.5), (4.5, 4.0));
        // `m.then(n)` applies `n` first: every term of the 2x3 product.
        let n = [7.0, 8.0, 9.0, 10.0, 11.0, 12.0];
        assert_eq!(m.then(n).0, [31.0, 46.0, 39.0, 58.0, 52.0, 76.0]);
        // The origin maps through `n`'s translation, then `m`.
        assert_eq!(m.then(n).apply(0.0, 0.0), m.apply(11.0, 12.0));
        assert_eq!(m.translate(1.0, -1.0).0, [1.0, 2.0, 3.0, 4.0, 3.0, 4.0]);
        assert_eq!(m.scale(2.0, -3.0).0, [2.0, 4.0, -9.0, -12.0, 5.0, 6.0]);
        let r = Matrix::identity().rotate(std::f32::consts::FRAC_PI_2).0;
        let want = [0.0, 1.0, -1.0, 0.0, 0.0, 0.0];
        assert!(
            r.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6),
            "{r:?}"
        );
    }

    #[test]
    fn line_widths_scale_by_the_root_of_the_area_scale() {
        let w = |m: [f32; 4], width: f32| {
            device_line_width(&Matrix([m[0], m[1], m[2], m[3], 9.0, 9.0]), width)
        };
        assert_eq!(w([1.0, 0.0, 0.0, 1.0], 3.0), 3.0);
        assert_eq!(w([4.0, 0.0, 0.0, 9.0], 1.0), 6.0, "sqrt(36)");
        assert_eq!(w([2.0, 1.0, 1.0, 3.0], 1.0), 5.0_f32.sqrt(), "ad - bc = 5");
        assert_eq!(w([0.0, 2.0, 2.0, 0.0], 1.0), 2.0, "|ad - bc| = 4");
        // A singular matrix keeps the user width; a negative width is no width.
        assert_eq!(w([0.0, 0.0, 0.0, 0.0], 2.0), 2.0);
        assert_eq!(w([1.0, 2.0, 2.0, 4.0], 2.0), 2.0);
        assert_eq!(w([1.0, 0.0, 0.0, 1.0], -1.0), 0.0);
    }

    /// The flattened points of one arc on an empty path, through the identity.
    fn arc(start: f32, end: f32, ccw: bool) -> Vec<(f32, f32)> {
        let mut path = Vec::new();
        arc_into(
            &mut path,
            &Matrix::identity(),
            10.0,
            20.0,
            5.0,
            start,
            end,
            ccw,
        );
        path.into_iter().flat_map(|s| s.pts).collect()
    }

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4
    }

    #[test]
    fn arcs_flatten_into_64_segments_per_turn_at_least_6() {
        use std::f32::consts::{FRAC_PI_2, PI, TAU};
        // A full turn: 64 segments (65 points) from and back to angle 0.
        let full = arc(0.0, TAU, false);
        assert_eq!(full.len(), 65);
        assert!(near(full[0], (15.0, 20.0)) && near(full[64], (15.0, 20.0)));
        assert!(
            near(full[16], (10.0, 25.0)),
            "a quarter turn clockwise is +y"
        );
        // Half a turn: 32; a quarter: 16; a sliver: the minimum 6.
        assert_eq!(arc(0.0, PI, false).len(), 33);
        assert_eq!(arc(0.0, FRAC_PI_2, false).len(), 17);
        let sliver = arc(0.0, 0.01, false);
        assert_eq!(sliver.len(), 7);
        assert!(near(
            sliver[6],
            (10.0 + 5.0 * 0.01_f32.cos(), 20.0 + 5.0 * 0.01_f32.sin())
        ));
        // Points are evenly spaced in angle: the midpoint of a half turn is at a quarter.
        assert!(near(arc(0.0, PI, false)[16], (10.0, 25.0)));
        // More than a turn draws one turn, ending where it started.
        let laps = arc(0.0, 7.0 * PI, false);
        assert_eq!(laps.len(), 65);
        assert!(near(laps[64], (15.0, 20.0)));
        // A radius of zero or less adds nothing.
        let mut path = Vec::new();
        arc_into(
            &mut path,
            &Matrix::identity(),
            1.0,
            1.0,
            0.0,
            0.0,
            1.0,
            false,
        );
        arc_into(
            &mut path,
            &Matrix::identity(),
            1.0,
            1.0,
            -2.0,
            0.0,
            1.0,
            false,
        );
        assert!(path.is_empty());
    }

    #[test]
    fn arc_sweeps_follow_the_direction_and_wrap_once() {
        use std::f32::consts::{FRAC_PI_2, PI};
        // Clockwise from pi to 0 wraps forward through 3pi/2 (up, -y).
        let cw = arc(PI, 0.0, false);
        assert_eq!(cw.len(), 33);
        assert!(
            near(cw[0], (5.0, 20.0)) && near(cw[16], (10.0, 15.0)) && near(cw[32], (15.0, 20.0))
        );
        // Anticlockwise from 0 to pi wraps back through -pi/2 (up).
        let ccw = arc(0.0, PI, true);
        assert_eq!(ccw.len(), 33);
        assert!(near(ccw[16], (10.0, 15.0)) && near(ccw[32], (5.0, 20.0)));
        // Anticlockwise from pi/2 down to -pi/2 needs no wrap: through 0 (+x).
        let right = arc(FRAC_PI_2, -FRAC_PI_2, true);
        assert_eq!(right.len(), 33);
        assert!(near(right[16], (15.0, 20.0)));
        // Equal angles are an empty sweep in either direction: the start point only.
        for ccw in [false, true] {
            let still = arc(1.0, 1.0, ccw);
            assert_eq!(still.len(), 7);
            assert!(still.iter().all(|&p| near(p, still[0])), "{ccw}");
        }
    }

    #[test]
    fn paths_continue_from_the_current_point() {
        let mut path = Vec::new();
        append_point(&mut path, (1.0, 1.0));
        append_point(&mut path, (2.0, 1.0));
        assert_eq!(
            path.len(),
            1,
            "a bare lineTo opens the path, the next one extends it"
        );
        assert_eq!(path[0].pts, [(1.0, 1.0), (2.0, 1.0)]);
        path[0].closed = true;
        append_point(&mut path, (5.0, 5.0));
        assert_eq!(path.len(), 2);
        assert_eq!(
            path[1].pts,
            [(1.0, 1.0), (5.0, 5.0)],
            "from the closed subpath's start"
        );
        assert!(!path[1].closed);
        // An arc after a moveTo connects from it.
        let mut arcs = vec![SubPath {
            pts: vec![(0.0, 0.0)],
            closed: false,
        }];
        arc_into(
            &mut arcs,
            &Matrix::identity(),
            10.0,
            0.0,
            1.0,
            0.0,
            1.0,
            false,
        );
        assert_eq!(arcs.len(), 1);
        assert_eq!(arcs[0].pts[0], (0.0, 0.0));
        assert_eq!(arcs[0].pts[1], (11.0, 0.0));
    }

    #[test]
    fn glyphs_are_placed_by_their_advances_and_mark_offsets() {
        // A combining acute over `q` (no precomposed glyph) is positioned by its shaping
        // offsets; each glyph traces at x + the advances so far + its x offset, baseline
        // y - its y offset.
        let st = State {
            font_px: 40.0,
            font_families: vec!["serif".to_string()],
            ..State::default()
        };
        let face = resolve_face(st.fonts, &st.font_families, 400, false);
        let shaped = face.shape("q\u{301}x");
        assert!(
            shaped.iter().any(|g| g.x_offset != 0 || g.y_offset != 0),
            "{shaped:?}"
        );
        let scale = 40.0 / f32::from(face.units_per_em());
        let ttf = crate::glyph::outline_face(&face);
        let mut sink = FlattenSink {
            ctm: st.ctm,
            subs: Vec::new(),
            cur: Vec::new(),
        };
        let mut pen = 3.0;
        for g in &shaped {
            let at = crate::glyph::Pen {
                origin_x: pen + g.x_offset as f32 * scale,
                baseline_y: 50.0 - g.y_offset as f32 * scale,
                scale,
            };
            crate::glyph::trace_glyph(&ttf, g.glyph_id, at, &mut sink);
            sink.flush();
            pen += g.x_advance as f32 * scale;
        }
        let got = glyph_subpaths(&st, "q\u{301}x", 3.0, 50.0);
        assert_eq!(got.len(), sink.subs.len());
        for (a, b) in got.iter().zip(&sink.subs) {
            assert_eq!(a.pts, b.pts);
        }
        // The mark sits above the q's x-height, not below the baseline.
        let mark_top = got
            .iter()
            .flat_map(|s| &s.pts)
            .map(|p| p.1)
            .fold(f32::INFINITY, f32::min);
        assert!(mark_top < 50.0 - 20.0, "{mark_top}");
    }

    #[test]
    fn font_shorthand_tolerates_whitespace_runs() {
        // Single space (baseline).
        let (size, fams) = parse_font("bold 20px Arial");
        assert_eq!(size, 20.0);
        assert_eq!(fams, vec!["Arial".to_string()]);
        // Double space before the size token must not desync the family tail.
        let (size2, fams2) = parse_font("bold  20px Arial, sans-serif");
        assert_eq!(size2, 20.0);
        assert_eq!(fams2, vec!["Arial".to_string(), "sans-serif".to_string()]);
        // Leading/interior runs, pt→px conversion.
        let (size3, fams3) = parse_font("  italic   12pt   'Times New Roman'");
        assert_eq!(size3, 16.0); // 12pt * 96/72
        assert_eq!(fams3, vec!["Times New Roman".to_string()]);
    }
}
