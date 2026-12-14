//! CanvasRenderingContext2D `measureText` (miaskiewicz/turbo-dom#237): the context's `font`
//! resolves a face from the host's font registry ([`set_canvas_fonts`]) and
//! turbo-dom-layout measures the run like Chrome 156
//! ([`FontFace::canvas_text_metrics`](turbo_dom_layout::FontFace::canvas_text_metrics));
//! this module only parses the font and applies the `textAlign` / `textBaseline` offsets.
use super::*;
use turbo_dom_layout::{
    CanvasShaping, CanvasTextMetrics, CanvasTextOptions, FontFace, FontRegistry,
};
use turbo_dom_parser::rtdom::css_shorthand;

/// The fonts canvas `measureText` resolves `ctx.font` against, per context.
struct CanvasFonts(FontRegistry);

/// Give the canvases of `context` their fonts: the host's registry of the page's loaded
/// `@font-face` faces and whichever system fonts it lays the page out with (turbo-surf
/// passes the registry its live layout uses, e.g. `FontRegistry::system(Html)` plus the
/// fetched faces). Without one the canvas measures with turbo-dom-layout's bundled faces.
pub fn set_canvas_fonts(context: v8::Local<v8::Context>, fonts: FontRegistry) {
    context.set_slot(std::rc::Rc::new(CanvasFonts(fonts)));
}

/// A canvas `font` resolved to what face selection needs.
#[derive(Debug, PartialEq)]
struct CanvasFont {
    size: f32,
    weight: u16,
    italic: bool,
    families: Vec<String>,
}

/// The canvas default, `10px sans-serif`.
fn default_font() -> CanvasFont {
    CanvasFont {
        size: 10.0,
        weight: 400,
        italic: false,
        families: vec!["sans-serif".into()],
    }
}

/// An absolute `font-size` in px (relative sizes resolve against the 10px default).
fn font_size(value: &str) -> Option<f32> {
    const UNITS: &[(&str, f32)] = &[
        ("px", 1.0),
        ("pt", 4.0 / 3.0),
        ("pc", 16.0),
        ("in", 96.0),
        ("cm", 96.0 / 2.54),
        ("mm", 96.0 / 25.4),
        ("q", 96.0 / 101.6),
        ("rem", 10.0),
        ("em", 10.0),
        ("%", 0.1),
    ];
    UNITS.iter().find_map(|(unit, px)| {
        let number = value.strip_suffix(unit)?.parse::<f32>().ok()?;
        Some(number * px).filter(|size| size.is_finite() && *size >= 0.0)
    })
}

fn font_weight(value: &str) -> u16 {
    match value {
        "bold" | "bolder" => 700,
        "lighter" => 100,
        other => other
            .parse::<f32>()
            .map_or(400, |weight| weight.clamp(1.0, 1000.0) as u16),
    }
}

/// `ctx.font` through turbo-dom's `font` shorthand grammar; `None` for a value Chrome's
/// canvas ignores.
fn parse_font(value: &str) -> Option<CanvasFont> {
    let mut font = default_font();
    for longhand in css_shorthand::expand("font", value)? {
        let value = longhand.value.trim().to_ascii_lowercase();
        match longhand.name {
            "font-size" => font.size = font_size(&value)?,
            "font-weight" => font.weight = font_weight(&value),
            "font-style" => font.italic = value != "normal",
            "font-family" => {
                font.families = longhand
                    .value
                    .split(',')
                    .map(|family| family.trim().trim_matches(['"', '\'']).trim().to_string())
                    .filter(|family| !family.is_empty())
                    .collect();
            }
            _ => {}
        }
    }
    Some(font)
}

/// The context's text attributes besides `font`, as the binding reflects them
/// (`letterSpacing` / `wordSpacing` are already-validated CSS lengths).
#[derive(Debug, Default)]
struct TextAttributes {
    letter_spacing: String,
    word_spacing: String,
    kerning: String,
    rendering: String,
}

/// Split a spacing length into its number and lowercase unit when the unit is a CSS
/// `<length>` unit Chrome 156 parses (turbo-dom's `css_shorthand::LENGTH_UNITS`).
fn length_parts(value: &str) -> Option<(f32, String)> {
    let split = value.rfind(|c: char| !c.is_ascii_alphabetic())? + 1;
    let (number, unit) = value.split_at(split);
    let unit = unit.to_ascii_lowercase();
    css_shorthand::LENGTH_UNITS
        .contains(&unit.as_str())
        .then_some(())?;
    Some((number.parse().ok()?, unit))
}

/// A validated canvas spacing length in px under `face` at `size`, as Chrome 156 resolves
/// it for a canvas: the root-relative units against the canvas font itself (`rem` = `em`,
/// `rex` = `ex`, ...), `ch` the advance of "0", `ic` the advance of U+6C34 (else 1em),
/// `cap` the cap height, and the line-height, viewport and container units 0.
fn spacing_px(value: &str, face: &FontFace, size: f32) -> f32 {
    let Some((number, unit)) = length_parts(value) else {
        return 0.0;
    };
    let unit_px = match unit.trim_start_matches('r') {
        "em" => size,
        "ex" => face.x_height_px(size),
        "ch" => face.measure_canvas("0", size) as f32,
        "ic" => face.ideographic_advance_px(size).unwrap_or(size),
        "cap" => face.cap_height_px(size),
        _ => font_size(&format!("1{unit}")).unwrap_or(0.0),
    };
    number * unit_px
}

/// `__canvasLengthUnitNative(unit)`: whether a spacing length may carry `unit`.
pub(super) fn length_unit_native(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let unit = arg_str(scope, &args, 0);
    rv.set_bool(length_parts(&format!("1{unit}")).is_some());
}

/// `fontKerning` / `textRendering` to Blink's shaping mode.
fn shaping(kerning: &str, rendering: &str) -> CanvasShaping {
    match (kerning, rendering) {
        ("none", _) => CanvasShaping::NoKerning,
        ("normal", _) | (_, "optimizeLegibility" | "geometricPrecision") => CanvasShaping::WholeRun,
        _ => CanvasShaping::WordByWord,
    }
}

/// The run's metrics at the alphabetic baseline under `font` (an unparsable font measures
/// as the default) and the other text attributes.
fn measure(
    fonts: Option<&FontRegistry>,
    text: &str,
    font: &str,
    direction: &str,
    attributes: &TextAttributes,
) -> CanvasTextMetrics {
    let font = parse_font(font).unwrap_or_else(default_font);
    let bundled;
    let registry = if let Some(fonts) = fonts {
        fonts
    } else {
        bundled = FontRegistry::new();
        &bundled
    };
    let families: Vec<&str> = font.families.iter().map(String::as_str).collect();
    let face = registry
        .select(&families, font.weight, font.italic)
        .expect("turbo-dom-layout's bundled faces are always registered");
    let options = CanvasTextOptions {
        letter_spacing: spacing_px(&attributes.letter_spacing, face, font.size),
        word_spacing: spacing_px(&attributes.word_spacing, face, font.size),
        shaping: shaping(&attributes.kerning, &attributes.rendering),
    };
    // Chrome chooses the face covering a space for the canvas font box. If
    // none of the requested families covers it, the default is serif.
    let box_face = if face.is_web_font() && !face.has_glyph(' ') {
        registry
            .resolve_glyph_in_families(&families, font.weight, font.italic, ' ')
            .or_else(|| registry.select(&["serif"], font.weight, font.italic))
            .unwrap_or(face)
    } else {
        face
    };
    let box_metrics = (!std::ptr::eq(box_face, face))
        .then(|| box_face.canvas_text_metrics_with("", font.size, options));
    let with_box = |mut metrics: CanvasTextMetrics| {
        if let Some(box_metrics) = box_metrics {
            metrics.font_ascent = box_metrics.font_ascent;
            metrics.font_descent = box_metrics.font_descent;
            metrics.em_ascent = box_metrics.em_ascent;
            metrics.em_descent = box_metrics.em_descent;
        }
        metrics
    };
    let single_script = can_split_canvas_text(text);
    let mixed = can_split_mixed_direction(text, direction)
        && !single_script
        && can_split_mixed_ltr(text, options.shaping);
    let hebrew = matches!(direction, "ltr" | "rtl") && can_split_hebrew(text);
    let bidi = matches!(direction, "ltr" | "rtl")
        && (!text.chars().any(is_canvas_hebrew_mark)
            || options.shaping != CanvasShaping::NoKerning
            || (options.letter_spacing == 0.0 && options.word_spacing == 0.0))
        && (options.word_spacing == 0.0 || !text.contains(' '))
        && (!(text.contains(' ') || text.chars().any(|ch| ch.is_ascii_digit()))
            || options.shaping != CanvasShaping::WholeRun)
        && can_split_bidi(text);
    if bidi || ((single_script || mixed || hebrew) && text.chars().any(|ch| !face.has_glyph(ch))) {
        use unicode_script::UnicodeScript;
        let resolved = bidi.then(|| {
            let base = if direction == "rtl" {
                unicode_bidi::Level::rtl()
            } else {
                unicode_bidi::Level::ltr()
            };
            let info = unicode_bidi::BidiInfo::new(text, Some(base));
            info.reordered_levels(&info.paragraphs[0], 0..text.len())
        });
        let mut runs: Vec<(usize, &FontFace, Option<unicode_script::Script>)> = Vec::new();
        let mut fallbacks = std::collections::HashMap::new();
        let mut arabic_face: Option<&FontFace> = None;
        let mut hebrew_base_face: Option<&FontFace> = None;
        for (offset, ch) in text.char_indices() {
            let selected = if ch == ' ' && !face.has_glyph(ch) {
                box_face
            } else if face.has_glyph(ch) {
                face
            } else {
                *fallbacks.entry(ch).or_insert_with(|| {
                    registry
                        .resolve_glyph(&families, font.weight, font.italic, ch)
                        .unwrap_or(face)
                })
            };
            if bidi && is_canvas_hebrew_mark(ch) {
                if !selected.has_glyph(ch)
                    || hebrew_base_face.is_none_or(|prior| !std::ptr::eq(prior, selected))
                    || runs.last().is_none_or(|(start, _, _)| {
                        resolved
                            .as_ref()
                            .is_none_or(|levels| levels[*start] != levels[offset])
                    })
                {
                    return with_box(face.canvas_text_metrics_with(text, font.size, options));
                }
            } else if ('\u{05d0}'..='\u{05ea}').contains(&ch) {
                if bidi && !selected.has_glyph(ch) {
                    return with_box(face.canvas_text_metrics_with(text, font.size, options));
                }
                hebrew_base_face = Some(selected);
            } else {
                hebrew_base_face = None;
            }
            if bidi && (is_canvas_arabic(ch) || is_canvas_arabic_mark(ch)) {
                if !selected.has_glyph(ch)
                    || arabic_face.is_some_and(|prior| !std::ptr::eq(prior, selected))
                {
                    return with_box(face.canvas_text_metrics_with(text, font.size, options));
                }
                arabic_face = Some(selected);
            }
            if bidi
                && is_canvas_arabic_mark(ch)
                && runs.last().is_none_or(|(start, _, _)| {
                    resolved
                        .as_ref()
                        .is_none_or(|levels| levels[*start] != levels[offset])
                })
            {
                return with_box(face.canvas_text_metrics_with(text, font.size, options));
            }
            let script = (mixed || bidi).then(|| {
                if bidi && ch.is_ascii_digit() {
                    unicode_script::Script::Latin
                } else if bidi && is_canvas_arabic_mark(ch) {
                    unicode_script::Script::Arabic
                } else if bidi && is_canvas_hebrew_mark(ch) {
                    unicode_script::Script::Hebrew
                } else {
                    ch.script()
                }
            });
            if runs.last().is_none_or(|(start, previous, prior_script)| {
                !std::ptr::eq(*previous, selected)
                    || *prior_script != script
                    || resolved
                        .as_ref()
                        .is_some_and(|levels| levels[*start] != levels[offset])
            }) {
                runs.push((offset, selected, script));
                if runs.len() > 256 {
                    return with_box(face.canvas_text_metrics_with(text, font.size, options));
                }
            }
        }
        if bidi
            && options.shaping == CanvasShaping::NoKerning
            && text.chars().any(is_canvas_hebrew_mark)
        {
            for (index, (start, selected, _)) in runs.iter().enumerate() {
                let end = runs
                    .get(index + 1)
                    .map_or(text.len(), |(offset, _, _)| *offset);
                let part = &text[*start..end];
                if part.chars().any(is_canvas_hebrew_mark)
                    && !selected.canvas_hebrew_marks_no_kern_safe(part)
                {
                    return with_box(face.canvas_text_metrics_with(text, font.size, options));
                }
            }
        }
        let mut result = face.canvas_text_metrics_with("", font.size, options);
        let mut ink: Option<(f32, f32, f32, f32)> = None;
        let mut order: Vec<usize> = (0..runs.len()).collect();
        if bidi {
            let resolved = resolved.as_ref().expect("bidi levels");
            let levels: Vec<_> = runs
                .iter()
                .map(|(offset, _, _)| resolved[*offset])
                .collect();
            order = unicode_bidi::BidiInfo::reorder_visual(&levels);
        } else if hebrew {
            order.reverse();
        } else if mixed && direction == "rtl" {
            if text.ends_with(' ') {
                order.rotate_right(1);
            }
            if text.starts_with(' ') {
                let leading = order.iter().position(|&index| index == 0).unwrap();
                order.remove(leading);
                order.push(0);
            }
        }
        for index in order {
            let (start, selected, _) = &runs[index];
            let end = runs
                .get(index + 1)
                .map_or(text.len(), |(offset, _, _)| *offset);
            let edge_space = mixed
                && direction == "rtl"
                && ((*start == 0 && text.starts_with(' '))
                    || (end == text.len() && text.ends_with(' ')));
            let part_options = if edge_space {
                CanvasTextOptions {
                    word_spacing: 0.0,
                    ..options
                }
            } else {
                options
            };
            let part =
                selected.canvas_text_metrics_with(&text[*start..end], font.size, part_options);
            if part.ink_left != 0.0
                || part.ink_right != 0.0
                || part.ink_ascent != 0.0
                || part.ink_descent != 0.0
            {
                let left = result.width as f32 - part.ink_left;
                let right = result.width as f32 + part.ink_right;
                ink = Some(match ink {
                    Some((l, r, a, d)) => (
                        l.min(left),
                        r.max(right),
                        a.max(part.ink_ascent),
                        d.max(part.ink_descent),
                    ),
                    None => (left, right, part.ink_ascent, part.ink_descent),
                });
            }
            result.width += part.width;
        }
        if let Some((left, right, ascent, descent)) = ink {
            result.ink_left = -left;
            result.ink_right = right;
            result.ink_ascent = ascent;
            result.ink_descent = descent;
        }
        return with_box(result);
    }
    with_box(face.canvas_text_metrics_with(text, font.size, options))
}

/// How far the `textAlign` anchor sits right of the run's start.
fn align_offset(align: &str, direction: &str, width: f32) -> f32 {
    let rtl = direction == "rtl";
    match align {
        "center" => width / 2.0,
        "right" => width,
        "end" if !rtl => width,
        "start" if rtl => width,
        _ => 0.0,
    }
}

/// The hanging baseline: `kHangingAsPercentOfAscent` (80) of the ascent, divided by 100 in
/// `f32` as Blink does (not a multiply by 0.8, which rounds differently).
fn hanging(m: &CanvasTextMetrics) -> f32 {
    m.font_ascent * 80.0 / 100.0
}

/// How far the `textBaseline` sits above the alphabetic baseline (Blink
/// `TextMetrics::GetFontBaseline`).
fn baseline_offset(baseline: &str, m: &CanvasTextMetrics) -> f32 {
    match baseline {
        "top" => m.em_ascent,
        "hanging" => hanging(m),
        "middle" => (m.em_ascent - m.em_descent) / 2.0,
        "ideographic" => -m.font_descent,
        "bottom" => -m.em_descent,
        _ => 0.0,
    }
}

/// The `TextMetrics` fields in the binding's order: width, actualBoundingBox{Left, Right,
/// Ascent, Descent}, fontBoundingBox{Ascent, Descent}, hangingBaseline,
/// alphabeticBaseline, ideographicBaseline.
fn fields(m: &CanvasTextMetrics, align: &str, baseline: &str, direction: &str) -> [f64; 10] {
    let dx = align_offset(align, direction, m.width as f32);
    let dy = baseline_offset(baseline, m);
    [
        m.width,
        f64::from(m.ink_left + dx),
        f64::from(m.ink_right - dx),
        f64::from(m.ink_ascent - dy),
        f64::from(m.ink_descent + dy),
        f64::from(m.font_ascent - dy),
        f64::from(m.font_descent + dy),
        f64::from(hanging(m) - dy),
        f64::from(-dy),
        f64::from(-m.font_descent - dy),
    ]
}

// Admit only text whose runs do not mix directional scripts or combining marks.
fn can_split_canvas_text(text: &str) -> bool {
    use unicode_bidi::{bidi_class, BidiClass};
    use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
    use unicode_script::{Script, UnicodeScript};

    if text.is_empty() || text.len() > 8192 {
        return false;
    }
    let mut script = None;
    for ch in text.chars() {
        if matches!(ch, ' '..='@' | '['..='`' | '{'..='~') {
            continue;
        }
        if ch.general_category_group() != GeneralCategoryGroup::Letter
            || bidi_class(ch) != BidiClass::L
        {
            return false;
        }
        let next = ch.script();
        if !matches!(next, Script::Latin | Script::Greek | Script::Cyrillic) {
            return false;
        }
        if script.is_some_and(|prior| prior != next) {
            return false;
        }
        script = Some(next);
    }
    true
}

// Keep Arabic joining runs in one face. Exclude marks and joining controls.
fn is_canvas_arabic(ch: char) -> bool {
    ('\u{0621}'..='\u{063a}').contains(&ch) || ('\u{0641}'..='\u{064a}').contains(&ch)
}

fn is_canvas_arabic_mark(ch: char) -> bool {
    ('\u{064b}'..='\u{065f}').contains(&ch)
}

fn is_canvas_hebrew_mark(ch: char) -> bool {
    ('\u{05b0}'..='\u{05bd}').contains(&ch)
}

// Strong Latin, Hebrew and Arabic letters, ASCII digits and spaces.
fn can_split_bidi(text: &str) -> bool {
    let hebrew = |ch| ('\u{05d0}'..='\u{05ea}').contains(&ch);
    let mut arabic_base = false;
    let mut hebrew_base = false;
    text.len() <= 8192
        && text.chars().all(|ch| {
            if is_canvas_arabic_mark(ch) {
                return arabic_base;
            }
            if is_canvas_hebrew_mark(ch) {
                return hebrew_base;
            }
            arabic_base = is_canvas_arabic(ch);
            hebrew_base = hebrew(ch);
            ch == ' ' || ch.is_ascii_alphanumeric() || hebrew_base || arabic_base
        })
        && text.chars().any(|ch| hebrew(ch) || is_canvas_arabic(ch))
        && (text
            .chars()
            .any(|ch| ch.is_ascii_alphanumeric() || ch == ' ' || is_canvas_hebrew_mark(ch))
            || (text.chars().any(hebrew) && text.chars().any(is_canvas_arabic)))
}

// Strong Hebrew letters form one RTL embedding in either paragraph direction.
fn can_split_hebrew(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 8192
        && text
            .chars()
            .all(|ch| ('\u{05d0}'..='\u{05ea}').contains(&ch))
}

// Direction must have an explicit base for mixed-script run ordering.
fn can_split_mixed_direction(_text: &str, direction: &str) -> bool {
    direction == "ltr" || direction == "rtl"
}

// The mixed-script path admits strong LTR letters and separately shaped spaces.
// Other neutral characters and combining marks remain on the existing path.
fn can_split_mixed_ltr(text: &str, shaping: CanvasShaping) -> bool {
    use unicode_bidi::{bidi_class, BidiClass};
    use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
    use unicode_script::{Script, UnicodeScript};
    !text.is_empty()
        && text.len() <= 8192
        && (!text.contains(' ') || shaping != CanvasShaping::WholeRun)
        && text.chars().all(|ch| {
            ch == ' '
                || (ch.general_category_group() == GeneralCategoryGroup::Letter
                    && bidi_class(ch) == BidiClass::L
                    && matches!(
                        ch.script(),
                        Script::Latin | Script::Greek | Script::Cyrillic
                    ))
        })
}

/// `__canvasMeasureTextNative(text, font, textAlign, textBaseline, direction,
/// letterSpacing, wordSpacing, fontKerning, textRendering)`: the
/// `TextMetrics` fields ([`fields`]) as an array.
pub(super) fn measure_text_native(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let text = arg_str(scope, &args, 0);
    let font = arg_str(scope, &args, 1);
    let align = arg_str(scope, &args, 2);
    let baseline = arg_str(scope, &args, 3);
    let direction = arg_str(scope, &args, 4);
    let number =
        |scope: &mut v8::PinScope, i| args.get(i).number_value(scope).unwrap_or(0.0) as f32;
    let attributes = TextAttributes {
        letter_spacing: arg_str(scope, &args, 5),
        word_spacing: arg_str(scope, &args, 6),
        kerning: arg_str(scope, &args, 7),
        rendering: arg_str(scope, &args, 8),
    };
    let fonts = scope.get_current_context().get_slot::<CanvasFonts>();
    let metrics = measure(
        fonts.as_deref().map(|fonts| &fonts.0),
        &text,
        &font,
        &direction,
        &attributes,
    );
    let values = fields(&metrics, &align, &baseline, &direction)
        .map(|value| v8::Number::new(scope, value).into());
    rv.set(v8::Array::new_with_elements(scope, &values).into());
}

#[cfg(test)]
mod tests {
    #[test]
    fn split_font_gate_rejects_mixed_and_combining_text() {
        assert!(super::can_split_bidi("Aאב"));
        assert!(super::can_split_bidi("A אב"));
        assert!(super::can_split_bidi("A 123אב"));
        assert!(super::can_split_bidi("אב 123"));
        assert!(super::can_split_bidi("ב\u{05b0} W"));
        assert!(super::can_split_bidi("ב\u{05b0}"));
        assert!(!super::can_split_bidi("ب\u{05b0} W"));
        assert!(!super::can_split_bidi("W\u{05b0} ב"));
        assert!(super::can_split_bidi("سلام W"));
        assert!(super::can_split_bidi("س\u{064e} W"));
        assert!(super::can_split_bidi("س\u{065f} W"));
        assert!(!super::can_split_bidi("W\u{064e} س"));
        assert!(super::can_split_bidi("אב "));
        assert!(!super::can_split_bidi("אב"));
        assert!(!super::can_split_bidi("A.אב"));
        assert!(super::can_split_bidi("Aא\u{05b0}"));
        assert!(super::can_split_hebrew("אבג"));
        assert!(!super::can_split_hebrew("אב A"));
        assert!(!super::can_split_hebrew("א\u{05b0}"));
        assert!(super::can_split_canvas_text("Ж Я 123"));
        assert!(super::can_split_canvas_text("α β 123"));
        assert!(super::can_split_mixed_direction("αЖW", "rtl"));
        assert!(super::can_split_mixed_direction("αЖ W", "rtl"));
        assert!(super::can_split_mixed_direction(" αЖW", "rtl"));
        assert!(super::can_split_mixed_direction("αЖW ", "rtl"));
        assert!(!super::can_split_mixed_direction("αЖW", "inherit"));
        assert!(super::can_split_mixed_ltr(
            "αЖW",
            super::CanvasShaping::WordByWord
        ));
        assert!(super::can_split_mixed_ltr(
            "α ЖW",
            super::CanvasShaping::WordByWord
        ));
        assert!(!super::can_split_mixed_ltr(
            "α ЖW",
            super::CanvasShaping::WholeRun
        ));
        assert!(!super::can_split_mixed_ltr(
            "αЖ\u{0301}",
            super::CanvasShaping::WordByWord
        ));
        assert!(!super::can_split_mixed_ltr(
            "αЖع",
            super::CanvasShaping::WordByWord
        ));
        assert!(super::can_split_canvas_text("ʰᴀW"));
        assert!(super::can_split_canvas_text("A\u{10780}"));
        assert!(!super::can_split_canvas_text("A😀"));
        assert!(!super::can_split_canvas_text("A\u{1e900}"));
        assert!(!super::can_split_canvas_text("αЖ"));
        assert!(!super::can_split_canvas_text("αϢ"));
        assert!(!super::can_split_canvas_text("Ϣ"));
        assert!(!super::can_split_canvas_text("αW"));
        assert!(!super::can_split_canvas_text("α\u{0342}"));
        assert!(!super::can_split_canvas_text("α\u{0374}"));
        assert!(!super::can_split_canvas_text("ЖW"));
        assert!(!super::can_split_canvas_text("Ж\u{0483}"));
        assert!(!super::can_split_canvas_text("éЖ"));
        assert!(!super::can_split_canvas_text("Жع"));
        assert!(!super::can_split_canvas_text(&"Ж".repeat(4097)));
    }

    use super::*;

    #[test]
    fn font_shorthand_resolves_size_weight_style_and_families() {
        let font = parse_font("italic bold 21.5px \"Liberation Serif\", 'Inter', serif").unwrap();
        assert_eq!(
            font,
            CanvasFont {
                size: 21.5,
                weight: 700,
                italic: true,
                families: vec!["Liberation Serif".into(), "Inter".into(), "serif".into()],
            }
        );
        let font = parse_font("oblique 300 18pt Inter").unwrap();
        assert_eq!((font.size, font.weight, font.italic), (24.0, 300, true));
        assert_eq!(parse_font("lighter 2em x").unwrap().weight, 100);
        assert_eq!(parse_font("bolder 1in x").unwrap().size, 96.0);
        assert_eq!(parse_font("normal 50% x").unwrap().size, 5.0);
        assert_eq!(parse_font("not a font"), None);
        assert_eq!(parse_font("12px"), None);
    }

    #[test]
    fn font_size_units() {
        assert_eq!(font_size("12pc"), Some(192.0));
        assert_eq!(font_size("2rem"), Some(20.0));
        assert!((font_size("2.54cm").unwrap() - 96.0).abs() < 1e-3);
        assert!((font_size("25.4mm").unwrap() - 96.0).abs() < 1e-3);
        assert_eq!(font_size("large"), None);
    }

    #[test]
    fn rtl_start_and_end_swap_anchors() {
        assert_eq!(align_offset("start", "rtl", 10.0), 10.0);
        assert_eq!(align_offset("end", "rtl", 10.0), 0.0);
        assert_eq!(align_offset("end", "ltr", 10.0), 10.0);
        assert_eq!(align_offset("left", "rtl", 10.0), 0.0);
    }

    #[test]
    fn an_unparsable_font_measures_as_the_default() {
        let fonts = FontRegistry::new();
        let attributes = TextAttributes::default();
        assert_eq!(
            measure(Some(&fonts), "Wave", "bogus", "ltr", &attributes),
            measure(None, "Wave", "10px sans-serif", "ltr", &attributes)
        );
    }

    #[test]
    fn spacing_units_resolve_against_the_canvas_font() {
        let fonts = FontRegistry::new();
        let face = fonts.select(&["sans-serif"], 400, false).unwrap();
        let px = |value| spacing_px(value, face, 20.0);
        assert_eq!(px("2px"), 2.0);
        assert_eq!(px("-1.5em"), -30.0);
        assert_eq!(px("1e1px"), 10.0);
        assert_eq!((px("2rem"), px("1rex")), (40.0, face.x_height_px(20.0)));
        assert_eq!(px("1rch"), face.measure_canvas("0", 20.0) as f32);
        assert_eq!(px("1cap"), face.cap_height_px(20.0));
        assert_eq!(px("1ic"), face.ideographic_advance_px(20.0).unwrap_or(20.0));
        assert_eq!((px("1vw"), px("1cqmin"), px("1rlh")), (0.0, 0.0, 0.0));
        assert_eq!(
            (px("3pt"), px("3PT"), px("2deg"), px("px")),
            (4.0, 4.0, 0.0, 0.0)
        );
    }

    #[test]
    fn kerning_and_rendering_choose_the_shaping() {
        assert_eq!(
            shaping("none", "optimizeLegibility"),
            CanvasShaping::NoKerning
        );
        assert_eq!(shaping("normal", "auto"), CanvasShaping::WholeRun);
        assert_eq!(
            shaping("auto", "geometricPrecision"),
            CanvasShaping::WholeRun
        );
        assert_eq!(shaping("auto", "optimizeSpeed"), CanvasShaping::WordByWord);
    }
}
