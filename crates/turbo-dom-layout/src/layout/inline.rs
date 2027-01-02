//! Multi-run inline layout (§5.2, AC-5.4). Generalizes `text::layout_text` (one
//! run) to a paragraph of styled runs: it itemizes each run into shaping segments
//! by per-glyph fallback face (`.notdef` + [`LintCode::NotdefGlyph`] when no face
//! covers a char), wraps words greedily across run boundaries, baseline-aligns
//! mixed font sizes, and applies `vertical-align`.
//!
//! Words break at white space, inside words per `word-break: break-all` /
//! `overflow-wrap`, at soft hyphens and, under `hyphens: auto`, at English
//! dictionary hyphenation points ([`WordBreaking`], [`AutoHyphens`],
//! turbo-dom#212, #213). Lines break in logical order and are then reordered
//! per UAX #9 ([`bidi`], miaskiewicz/turbo-dom#238). Deferred (per §2): justified
//! spacing (`Align::Justify` lays out left), hyphenation dictionaries for languages
//! other than English, and CJK (UAX #14) break opportunities.

use crate::error::{Diagnostics, LintCode, Span};
use crate::text::{Align, FontFace, FontRegistry};

use super::fragment::{NodeId, PositionedGlyph};
use super::value::{Rgba, VAlign};
#[path = "bidi.rs"]
pub(crate) mod bidi;
#[path = "hyphenate.rs"]
mod hyphenate;
#[path = "inline_advances.rs"]
mod inline_advances;
#[path = "native_text_advance.rs"]
mod native_text_advance;
pub use bidi::UnicodeBidi;
pub use hyphenate::{AutoHyphens, HyphenationLanguage};

/// One styled run of text entering inline layout. `face` is the run's primary
/// face (already selected); `families`/`weight`/`italic` drive per-glyph fallback.
#[derive(Debug, Clone)]
pub struct InlineRun {
    pub node_id: NodeId,
    pub text: String,
    pub face: FontFace,
    pub families: Vec<String>,
    pub weight: u16,
    pub italic: bool,
    pub font_size: f32,
    pub line_height: Option<f32>,
    pub letter_spacing: f32,
    pub color: Rgba,
    pub valign: VAlign,
    /// `white-space:nowrap`/`pre` — the run's inter-word spaces are not line-break
    /// opportunities, so its text stays on one line (menu tabs, buttons, nowrap
    /// labels). Modeled by folding those spaces into the word rather than emitting a
    /// breakable gap.
    pub nowrap: bool,
    /// `white-space: pre` / `pre-wrap` / `break-spaces`: the run's spaces do not
    /// collapse; each is a glyph of its word. A wrapping run (`pre-wrap` /
    /// `break-spaces`) may break after a run of them (CSS Text 3 §4.1.2).
    pub preserve_spaces: bool,
    /// `white-space: pre` / `pre-wrap` / `break-spaces` / `pre-line`: a newline is a
    /// preserved segment break, a forced line break (CSS Text 3 §4.1.1,
    /// miaskiewicz/turbo-dom#121 / #166).
    pub forced_newlines: bool,
    /// `text-transform` and the content language it maps with (CSS Text 3
    /// §2.1, miaskiewicz/turbo-dom#208). Applied while itemizing, so glyph cluster
    /// text is the transformed text while source clusters keep `text` offsets.
    pub text_transform: crate::text::TextTransform,
    /// The run's break opportunities inside words: `word-break`, `overflow-wrap`
    /// and `hyphens` (miaskiewicz/turbo-dom#212, #213).
    pub word_breaking: WordBreaking,
    /// Which characters stand upright in a vertical line (miaskiewicz/turbo-dom#239).
    pub upright: UprightText,
    /// Memoized advance of a single collapsible space in this run (`space_width`):
    /// the value depends only on `face` / `font_size` / `letter_spacing`, so it is
    /// constant for the run. `NaN` means "not yet computed". Avoids a shape-cache
    /// mutex lock + hash + `Arc` clone on every inter-word space during line
    /// building. Interior-mutable because the run is shared `&[InlineRun]` there;
    /// layout is single-threaded. Survives `..run.clone()` (same face/size).
    pub space_advance: std::cell::Cell<f32>,
}

/// The characters of a run that stand upright in a vertical line instead of turning a
/// quarter (CSS Writing Modes 4 §7.1): none in horizontal flow or under
/// `text-orientation: sideways`, the characters whose Unicode `Vertical_Orientation`
/// is U / Tu under `mixed` (a mark, selector or ZWJ follows the character before it),
/// every character under `upright`. An upright character
/// advances by the font's vertical advance (its ascent + descent: the fixture faces
/// have no `vmtx`) and stands centred on the line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UprightText {
    #[default]
    None,
    Mixed,
    All,
}

impl UprightText {
    /// The orientation of text styled `style` (its inherited `writing-mode` and
    /// `text-orientation`).
    #[must_use]
    pub fn of(style: &crate::ComputedStyle) -> UprightText {
        let mode = super::writing::WritingMode::of(style);
        if !super::writing::central_baseline(mode, style) {
            return UprightText::None;
        }
        if style.get("text-orientation").map(str::trim) == Some("upright") {
            UprightText::All
        } else {
            UprightText::Mixed
        }
    }

    /// Whether `c` stands upright.
    #[must_use]
    pub fn sets(self, c: char) -> bool {
        match self {
            UprightText::None => false,
            UprightText::Mixed => super::inline_boxes::sets_upright(c),
            UprightText::All => true,
        }
    }

    /// Whether `c` stands upright after a character that did (`Some(true)`) or did not
    /// (`Some(false)`), or at the start of a run (`None`): under `mixed` a mark, variation
    /// selector or ZWJ follows the previous character (UAX #50; R2 review #8).
    #[must_use]
    pub fn sets_after(self, c: char, previous: Option<bool>) -> bool {
        match previous {
            Some(previous)
                if self == UprightText::Mixed && super::inline_boxes::inherits_orientation(c) =>
            {
                previous
            }
            _ => self.sets(c),
        }
    }
}

/// The vertical advance of an upright glyph of `face` at `font_size`: its ascent +
/// descent.
fn upright_advance(face: &FontFace, font_size: f32) -> f32 {
    let metrics = face.html_metrics(font_size);
    metrics.ascent + metrics.descent
}

/// Where a run may break inside a word (CSS Text 3 §5): `word-break: break-all`
/// makes every typographic letter unit boundary a break opportunity,
/// `overflow-wrap: break-word | anywhere` (and the legacy `word-break: break-word`)
/// adds them only when the word cannot fit a line on its own, and a soft hyphen
/// (U+00AD) is an opportunity that draws a hyphen when taken unless
/// `hyphens: none`. Under `hyphens: auto` in a supported language ([`AutoHyphens`])
/// the dictionary hyphenation points are opportunities that draw a hyphen too.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WordBreaking {
    /// `word-break: break-all`.
    pub break_all: bool,
    /// `overflow-wrap: break-word | anywhere`, or `word-break: break-word`.
    pub emergency: bool,
    /// `hyphens: none`: soft hyphens are no break opportunity.
    pub hyphens_none: bool,
    /// `hyphens: auto` in a supported language: dictionary hyphenation.
    pub auto: Option<AutoHyphens>,
}

impl WordBreaking {
    /// From the computed `word-break`, `overflow-wrap` (or its `word-wrap` alias)
    /// and `hyphens` values.
    #[must_use]
    pub fn from_computed(
        word_break: Option<&str>,
        overflow_wrap: Option<&str>,
        hyphens: Option<&str>,
    ) -> Self {
        let word_break = word_break.map(str::trim);
        Self {
            break_all: word_break == Some("break-all"),
            emergency: word_break == Some("break-word")
                || matches!(
                    overflow_wrap.map(str::trim),
                    Some("break-word" | "anywhere")
                ),
            hyphens_none: hyphens.map(str::trim) == Some("none"),
            auto: None,
        }
    }

    /// With dictionary hyphenation from the computed `hyphens`, content language
    /// (`-webkit-locale`) and `hyphenate-limit-chars` ([`AutoHyphens::from_computed`]).
    #[must_use]
    pub fn with_auto_hyphens(
        self,
        hyphens: Option<&str>,
        locale: Option<&str>,
        limit_chars: Option<&str>,
    ) -> Self {
        Self {
            auto: AutoHyphens::from_computed(hyphens, locale, limit_chars),
            ..self
        }
    }
}

/// An atomic inline box (an `inline-block` or replaced `<img>`) that flows within
/// the line as one unbreakable unit of the given border-box size. The caller lays
/// the box out itself; `id` maps a placement back to that laid fragment.
#[derive(Debug, Clone, Copy)]
pub struct InlineAtom {
    pub id: usize,
    pub width: f32,
    pub height: f32,
    /// The box's `vertical-align`, driving where it sits in the line box: `Top`
    /// pins its top to the line top, `Bottom` its bottom to the line bottom,
    /// `Middle` centres it, `Super`/`Sub` shift it off the baseline (by
    /// [`valign_shift`] of `font_size`), else it sits on the baseline (the default).
    pub valign: VAlign,
    /// The box's font size — the basis for the `Super`/`Sub` baseline shift (a
    /// browser's superscript/subscript offset scales with the font in effect).
    pub font_size: f32,
    /// The box's own margins (border box → margin box). An inline-block reserves
    /// its margin box in the line: horizontal margins add to its inline advance,
    /// and vertical margins grow the line and offset the border box within it (a
    /// baseline atom sits with its *margin* box bottom on the baseline).
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    /// The zero-size place of an absolutely positioned or floated box: not in-flow
    /// content, so a line holding nothing else is a zero-height line box (CSS 2.1
    /// §9.4.2; miaskiewicz/turbo-dom#28 item 6).
    pub placeholder: bool,
    /// An `inline-block`'s own baseline, as an offset below its border-box top: its
    /// last in-flow line box's baseline (CSS 2.1 §10.8.1,
    /// miaskiewicz/turbo-dom#142). `None` (a replaced box, an empty box, or one
    /// whose `overflow` is not `visible`) puts the bottom margin edge on the
    /// baseline.
    pub baseline: Option<f32>,
}

impl InlineAtom {
    /// The atom's margin-box height (border box + vertical margins) — what it
    /// contributes to the line box.
    fn outer_height(&self) -> f32 {
        self.height + self.margin_top + self.margin_bottom
    }
    /// How far the atom's baseline sits below its margin-box top: its own baseline
    /// when it has one, else its bottom margin edge.
    fn ascent(&self) -> f32 {
        self.baseline
            .map_or(self.outer_height(), |baseline| self.margin_top + baseline)
    }
}

/// One inline-level piece in document order: a styled text run, an atomic box, or
/// a forced line break (`<br>`).
///
/// A `<br>` is a pure forced break: it ends the current line and continues on the
/// next, but contributes **no metrics of its own** (a browser ignores a `<br>`'s
/// own `line-height`). Each line's height instead comes from its content plus the
/// block's *strut* (see [`layout_paragraph_in`]), so the break advances by the
/// line-height in effect on the terminated line and an empty line from `<br><br>`
/// is exactly one strut tall — not a block of fixed height.
#[derive(Debug, Clone)]
pub enum Piece {
    NativeAtom(InlineAtom, f32),
    SourceBreak(InlineEdge),
    Edge(InlineEdge),
    Run(InlineRun),
    Atom(InlineAtom),
    Break,
}

/// Source-owned inline edge. Vertical decorations do not grow the line box.
#[derive(Debug, Clone)]
pub struct InlineEdge {
    pub node_id: NodeId,
    pub start: bool,
    pub advance: f32,
    pub face: FontFace,
    pub font_size: f32,
    pub line_height: Option<f32>,
    pub baseline_shift: f32,
    pub contributes_metrics: bool,
    pub valign: VAlign,
    /// The box is `direction: rtl`: its start edge is its right side.
    pub rtl: bool,
    /// The box's `unicode-bidi` (its explicit embedding, isolate or override).
    pub bidi: UnicodeBidi,
    /// Under `box-decoration-break: clone`, the advance of the box's OTHER side: every
    /// line fragment repeats both edges, so a line the box is open across reserves its
    /// end edge and the next line starts with its start edge (miaskiewicz/turbo-dom#244).
    pub clone_advance: Option<f32>,
}
#[derive(Debug, Clone)]
pub struct PlacedInlineEdge {
    pub edge: InlineEdge,
    pub x: f32,
    /// The edge draws its box side's decoration (border, padding, margin): a box
    /// fragment that bidi reordering left without that side has none.
    pub decorated: bool,
}

/// Where an atom landed: its `id` and top-left relative to the line's top-left.
#[derive(Debug, Clone, Copy)]
pub struct PlacedAtom {
    pub id: usize,
    pub x: f32,
    pub y: f32,
}

/// A contiguous run of glyphs sharing a face/size/color, positioned relative to
/// the line's top-left.
#[derive(Debug, Clone)]
pub struct GlyphRun {
    pub node_id: NodeId,
    pub glyphs: Vec<PositionedGlyph>,
    /// The shaped text the glyphs' cluster ranges index (turbo-dom#205).
    pub text: String,
    pub face: FontFace,
    pub font_size: f32,
    pub color: Rgba,
    /// The glyphs stand upright in a vertical line (see [`UprightText`]).
    pub upright: bool,
}

/// One laid-out line: its glyph runs, atom placements, used width, top offset,
/// and box height.
#[derive(Debug, Clone)]
pub struct InlineLine {
    pub inline_edges: Vec<PlacedInlineEdge>,
    pub baseline: f32,
    pub inline_origin: f32,
    pub runs: Vec<GlyphRun>,
    pub atoms: Vec<PlacedAtom>,
    pub width: f32,
    pub top: f32,
    pub height: f32,
    /// Horizontal offset of the line box from the paragraph's left edge — nonzero
    /// when a `float:left` (or the free region between floats) pushes this line's
    /// start to the right. Its available width shrinks by the same floats.
    pub indent: f32,
}

/// The result of laying out a paragraph of runs into a column of `max_width`.
#[derive(Debug, Clone)]
pub struct ParagraphLayout {
    pub lines: Vec<InlineLine>,
    pub width: f32,
    pub height: f32,
}

/// Actual shaper cluster and pen advance for one positioned glyph. Byte and
/// UTF-16 ranges refer to its original `InlineRun` text, not normalized glyph text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphSourceCluster {
    pub byte_start: usize,
    pub byte_end: usize,
    pub utf16_start: usize,
    pub utf16_end: usize,
    pub pen_x: f32,
    pub advance: f32,
    /// The direction selected by the actual native shaper for this segment.
    pub right_to_left: bool,
    /// True for source cells created by CSS whitespace collapse, including the
    /// first rendered space. Pre/nowrap glyph spaces retain ordinary provenance.
    pub collapsed_whitespace: bool,
    /// The cluster's bidi embedding level and its paragraph's (UAX #9,
    /// miaskiewicz/turbo-dom#238): caret hit testing prefers the lower level at a run
    /// boundary, as Blink does.
    pub bidi_level: u8,
    pub paragraph_level: u8,
}

/// Native output and parallel per-line, per-run, per-glyph source records.
#[derive(Debug, Clone)]
pub struct ParagraphSourceLayout {
    pub layout: ParagraphLayout,
    pub clusters: Vec<Vec<Vec<GlyphSourceCluster>>>,
    pub font_boxes: Vec<Vec<SourceFontBox>>,
}
/// A run's real baseline and native HTML font box, relative to its fragment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceFontBox {
    pub baseline: f32,
    pub ascent: f32,
    pub descent: f32,
}

struct SourceRun {
    run: GlyphRun,
    clusters: Vec<GlyphSourceCluster>,
    font_box: SourceFontBox,
}
struct SourceLine {
    line: InlineLine,
    clusters: Vec<Vec<GlyphSourceCluster>>,
    font_boxes: Vec<SourceFontBox>,
}

// --------------------------------------------------------------------------
// itemization: chars -> per-glyph fallback faces
// --------------------------------------------------------------------------

#[derive(Clone)]
struct CharInfo {
    byte_offset: usize,
    utf16_offset: usize,
    /// The end of the source range (`byte_offset`/`utf16_offset` start it) when
    /// `text-transform` changed the character, else `None` (the range is `ch`).
    source_end: Option<(usize, usize)>,
    ch: char,
    run: usize,
    face: FontFace,
    original: bool,
    invalid_unit: Option<u16>,
    /// Stands upright in a vertical line ([`UprightText::sets`]).
    upright: bool,
    /// The resolved bidi embedding level ([`bidi::paragraph_levels`]) and its
    /// paragraph's.
    level: u8,
    paragraph: u8,
}

fn resolve_face(ch: char, run: &InlineRun, reg: &FontRegistry) -> (FontFace, bool) {
    if run.face.has_glyph(ch) {
        return (run.face.clone(), false);
    }
    let families: Vec<&str> = run.families.iter().map(String::as_str).collect();
    match reg.resolve_glyph(&families, run.weight, run.italic, ch) {
        Some(face) => (face.clone(), false),
        None => (run.face.clone(), true),
    }
}

// A font may shape a whole combining cluster through normalization even when
// its cmap does not contain an individual mark. Native text snapshots consult
// real primary-font shaping before character fallback; the legacy PDF route
// keeps its existing itemization policy.
fn primary_cluster_coverage(
    run: &InlineRun,
    enabled: bool,
    original: Option<&[u16]>,
) -> Vec<(usize, bool)> {
    if !enabled {
        return Vec::new();
    }
    let mut coverage = std::collections::BTreeMap::new();
    for glyph in original
        .map_or_else(
            || run.face.shape_shared(&run.text),
            |units| run.face.shape_original_utf16(units),
        )
        .iter()
    {
        *coverage.entry(glyph.cluster as usize).or_insert(true) &= glyph.glyph_id != 0;
    }
    coverage.into_iter().collect()
}
fn primary_covers(coverage: &[(usize, bool)], byte: usize) -> bool {
    let index = coverage.partition_point(|value| value.0 <= byte);
    index.checked_sub(1).is_some_and(|index| coverage[index].1)
}

/// A run's characters after `text-transform` (miaskiewicz/turbo-dom#208).
enum RunChars {
    /// Untransformed: the source characters themselves.
    Source,
    /// Transformed: the output text and, per output character, its source range.
    Transformed {
        text: String,
        mapped: Vec<crate::text::transform::Mapped>,
        utf16: Vec<usize>,
    },
}

/// One character entering itemization: `byte` indexes the itemized text (the
/// transformed text when there is one), `byte_offset`/`utf16_offset` the source.
struct TransformedChar {
    ch: char,
    byte: usize,
    byte_offset: usize,
    utf16_offset: usize,
    source_end: Option<(usize, usize)>,
}

fn run_chars(run: &InlineRun, context: &mut crate::text::transform::WordContext) -> RunChars {
    let Some(mapped) =
        crate::text::transform::transform_run(&run.text, run.text_transform, context)
    else {
        return RunChars::Source;
    };
    // The UTF-16 offset of every source byte boundary (index = byte).
    let mut utf16 = vec![0; run.text.len() + 1];
    let mut unit = 0;
    for (byte, ch) in run.text.char_indices() {
        utf16[byte] = unit;
        unit += ch.len_utf16();
    }
    utf16[run.text.len()] = unit;
    RunChars::Transformed {
        text: mapped.iter().map(|m| m.ch).collect(),
        mapped,
        utf16,
    }
}

impl RunChars {
    fn iter<'a>(&'a self, source: &'a str) -> Box<dyn Iterator<Item = TransformedChar> + 'a> {
        match self {
            Self::Source => {
                let mut unit = 0;
                Box::new(source.char_indices().map(move |(byte, ch)| {
                    let utf16_offset = unit;
                    unit += ch.len_utf16();
                    TransformedChar {
                        ch,
                        byte,
                        byte_offset: byte,
                        utf16_offset,
                        source_end: None,
                    }
                }))
            }
            Self::Transformed {
                text,
                mapped,
                utf16,
            } => Box::new(
                text.char_indices()
                    .zip(mapped)
                    .map(|((byte, ch), m)| TransformedChar {
                        ch,
                        byte,
                        byte_offset: m.start,
                        utf16_offset: utf16[m.start],
                        source_end: Some((m.end, utf16[m.end])),
                    }),
            ),
        }
    }
}

fn flatten_chars(
    runs: &[InlineRun],
    reg: &FontRegistry,
    diags: &mut Diagnostics,
    capture_sources: bool,
    original_units: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
) -> Vec<CharInfo> {
    let mut out = Vec::new();
    let mut context = crate::text::transform::WordContext::default();
    for (i, run) in runs.iter().enumerate() {
        let mut missing = false;
        let original = original_units
            .and_then(|units| units.get(&run.node_id))
            .map(std::sync::Arc::as_ref);
        let chars = run_chars(run, &mut context);
        let coverage = match &chars {
            RunChars::Source => {
                primary_cluster_coverage(run, capture_sources || original.is_some(), original)
            }
            RunChars::Transformed { text, .. } => primary_cluster_coverage(
                &InlineRun {
                    text: text.clone(),
                    ..run.clone()
                },
                capture_sources || original.is_some(),
                None,
            ),
        };
        let mut native_faces = NativeFallbacks::default();
        let mut previous_upright = None;
        for TransformedChar {
            ch,
            byte,
            byte_offset,
            utf16_offset,
            source_end,
        } in chars.iter(&run.text)
        {
            if bidi::is_formatting(ch) {
                // Bidi formatting characters only steer the levels; never drawn.
                continue;
            }
            let invalid_unit = invalid_source_unit(original, utf16_offset, ch);
            let (face, notdef) = select_character_face(
                CharacterSelection {
                    ch,
                    byte,
                    unit: invalid_unit,
                    native: original.is_some(),
                    run,
                    fonts: reg,
                    coverage: &coverage,
                },
                &mut native_faces,
            );
            missing |= notdef;
            let upright = run.upright.sets_after(ch, previous_upright);
            previous_upright = Some(upright);
            out.push(CharInfo {
                byte_offset,
                utf16_offset,
                source_end,
                ch,
                run: i,
                face,
                original: original.is_some(),
                invalid_unit,
                upright,
                level: 0,
                paragraph: 0,
            });
        }
        if missing {
            diags.push(
                LintCode::NotdefGlyph,
                "glyph missing from all fonts",
                Span::default(),
            );
        }
    }
    out
}

struct CharacterSelection<'a> {
    ch: char,
    byte: usize,
    unit: Option<u16>,
    native: bool,
    run: &'a InlineRun,
    fonts: &'a FontRegistry,
    coverage: &'a [(usize, bool)],
}
#[allow(clippy::needless_pass_by_value)] // signature kept as relocated; borrowing instead changes nothing observable
fn select_character_face(
    selection: CharacterSelection<'_>,
    previous: &mut NativeFallbacks,
) -> (FontFace, bool) {
    let CharacterSelection {
        ch,
        byte,
        unit,
        native,
        run,
        fonts,
        coverage,
    } = selection;
    if native && !primary_covers(coverage, byte) {
        native_character_face(ch, unit, run, fonts, previous)
    } else {
        character_face(ch, byte, run, fonts, coverage)
    }
}

fn invalid_source_unit(original: Option<&[u16]>, offset: usize, character: char) -> Option<u16> {
    if character != char::REPLACEMENT_CHARACTER {
        return None;
    }
    original
        .and_then(|units| units.get(offset))
        .copied()
        .filter(|unit| (0xd800..=0xdfff).contains(unit))
}

#[derive(Default)]
struct NativeFallbacks {
    faces: Vec<FontFace>,
    invalid: Option<(FontFace, bool)>,
}

impl NativeFallbacks {
    fn cached(&self, ch: char, invalid: bool) -> Option<(FontFace, bool)> {
        if invalid {
            self.invalid.clone()
        } else {
            self.faces
                .iter()
                .find(|face| face.has_glyph(ch))
                .map(|face| (face.clone(), false))
        }
    }
    fn retain(&mut self, invalid: bool, selected: &(FontFace, bool)) {
        if invalid {
            self.invalid = Some(selected.clone());
        } else if !selected.1 {
            self.faces.push(selected.0.clone());
        }
    }
}
fn registered_fallback(ch: char, run: &InlineRun, fonts: &FontRegistry) -> Option<FontFace> {
    let (face, missing) = resolve_face(ch, run, fonts);
    (!missing).then_some(face)
}
fn native_character_face(
    ch: char,
    unit: Option<u16>,
    run: &InlineRun,
    fonts: &FontRegistry,
    previous: &mut NativeFallbacks,
) -> (FontFace, bool) {
    // Unknown-script original units do not compete with scalar fallback runs.
    if let Some(face) = previous.cached(ch, unit.is_some()) {
        return face;
    }
    let face = fonts
        .native_fallback(&run.face, ch, run.weight, run.italic)
        .or_else(|| registered_fallback(ch, run, fonts));
    let selected = face.map_or_else(|| resolve_face(ch, run, fonts), |face| (face, false));
    previous.retain(unit.is_some(), &selected);
    selected
}

fn character_face(
    ch: char,
    byte: usize,
    run: &InlineRun,
    fonts: &FontRegistry,
    coverage: &[(usize, bool)],
) -> (FontFace, bool) {
    if primary_covers(coverage, byte) && run.face.covers_unicode_range(ch) {
        (run.face.clone(), false)
    } else {
        resolve_face(ch, run, fonts)
    }
}

// --------------------------------------------------------------------------
// words & segments
// --------------------------------------------------------------------------

#[derive(Clone)]
struct Seg {
    baseline_shift: Option<f32>,
    source_bytes: usize,
    source_utf16: usize,
    /// Per character of a `text-transform`ed `text`: its byte offset in `text`
    /// and its source `(byte, utf16)` start and end. `None` when `text` is the
    /// source itself (offsets are then `source_bytes`/`source_utf16` + local).
    source_map: Option<Vec<SourceChar>>,
    face: FontFace,
    primary_face: FontFace,
    original_units: Option<Vec<u16>>,
    text: String,
    font_size: f32,
    color: Rgba,
    valign: VAlign,
    letter_spacing: f32,
    line_height: Option<f32>,
    node_id: NodeId,
    width: f32,
    native_width: f64,
    /// Native HTML only: the kerning pair adjustment Chrome's whole-item shaping puts on
    /// this segment's logically last glyph against a following space
    /// (`inline_advances::prepare`; included in `native_width`).
    trailing_kern: f64,
    /// The segment's bidi embedding level (every character's) and its paragraph's.
    level: u8,
    paragraph: u8,
    /// Native HTML only: the second half of a split `kern`-table pair across the space
    /// before this segment, on its logically first glyph (`inline_advances::prepare`;
    /// included in `native_width`).
    leading_kern: f64,
    /// Upright glyphs ([`UprightText`]): each advances by [`upright_advance`].
    upright: bool,
}

#[derive(Clone)]
struct Word {
    atom_shift: f32,
    spaces: Vec<Seg>,
    leading_spaces: Vec<Seg>,
    advance_space: Option<Seg>,
    native_space: Option<(NodeId, f64)>,
    edges: Vec<(usize, InlineEdge)>,
    segs: Vec<Seg>,
    width: f32,
    space_after: f32,
    /// An atomic inline box occupying this word's slot (its `segs` are empty).
    atom: Option<InlineAtom>,
    /// A forced line break (`<br>`): a zero-width, metric-less word (empty `segs`,
    /// no `atom`) that flushes the current line once placed on it.
    break_after: bool,
    /// The word split at its `overflow-wrap` opportunities, used only when the
    /// whole word cannot fit a line (miaskiewicz/turbo-dom#212).
    emergency: Option<Vec<Word>>,
    /// The word as it is drawn when a line ends after it at its trailing soft
    /// hyphen: the U+00AD replaced by a hyphen (miaskiewicz/turbo-dom#213), or
    /// with a hyphen after it at a dictionary hyphenation point.
    hyphen: Option<Box<Word>>,
    /// The word ends at a dictionary hyphenation point: the next word goes on with
    /// the same source word.
    dictionary_break: bool,
    /// On the first part of a paragraph's last source word that has dictionary
    /// hyphenation points: the whole word's width. Like Chrome, that word is not
    /// hyphenated on a line holding earlier content; it moves to the next line.
    last_word_width: Option<f32>,
    /// The end edges of the inline boxes closing right after this word (closing-only
    /// words, no space between): no break opportunity separates them, so the word fits
    /// a line only with them (Chrome 156: paint fixtures `inline-clone-reserve*`).
    close_after: f32,
    /// The bidi level of the white space after the word (`None`: no such space).
    space_level: Option<u8>,
    /// The bidi level of the atom (U+FFFC is a neutral).
    atom_level: u8,
}

fn seg_key(c: &CharInfo) -> (usize, &str, u16, bool, bool, u8) {
    (
        c.run,
        c.face.family(),
        c.face.weight(),
        c.face.is_italic(),
        c.upright,
        c.level,
    )
}

fn make_seg(chars: &[CharInfo], runs: &[InlineRun]) -> Seg {
    let text: String = chars.iter().map(|c| c.ch).collect();
    let run = &runs[chars[0].run];
    let face = chars[0].face.clone();
    let original_units = segment_original_units(chars);
    let upright = chars[0].upright;
    let rtl = chars[0].level % 2 == 1;
    let width = if upright {
        // One vertical advance per cluster: a combining mark, variation selector or ZWJ
        // joins the character before it.
        let clusters = chars
            .iter()
            .filter(|c| !super::inline_boxes::inherits_orientation(c.ch))
            .count();
        clusters as f32 * (upright_advance(&face, run.font_size) + run.letter_spacing)
    } else {
        original_units.as_deref().map_or_else(
            || face.measure_in(&text, run.font_size, run.letter_spacing, rtl),
            |units| face.measure_original_utf16(units, run.font_size, run.letter_spacing),
        )
    };
    Seg {
        baseline_shift: None,
        source_bytes: chars[0].byte_offset,
        source_utf16: chars[0].utf16_offset,
        source_map: segment_source_map(chars),
        face,
        primary_face: run.face.clone(),
        original_units,
        text,
        font_size: run.font_size,
        color: run.color,
        valign: run.valign,
        letter_spacing: run.letter_spacing,
        line_height: run.line_height,
        node_id: run.node_id,
        width,
        native_width: f64::from(width),
        trailing_kern: 0.0,
        level: chars[0].level,
        paragraph: chars[0].paragraph,
        leading_kern: 0.0,
        upright,
    }
}

#[derive(Debug, Clone, Copy)]
struct SourceChar {
    text_byte: usize,
    start: (usize, usize),
    end: (usize, usize),
}

fn segment_source_map(chars: &[CharInfo]) -> Option<Vec<SourceChar>> {
    chars.iter().any(|c| c.source_end.is_some()).then(|| {
        let mut text_byte = 0;
        chars
            .iter()
            .map(|c| {
                let start = (c.byte_offset, c.utf16_offset);
                let end = c.source_end.unwrap_or((
                    c.byte_offset + c.ch.len_utf8(),
                    c.utf16_offset + c.ch.len_utf16(),
                ));
                let entry = SourceChar {
                    text_byte,
                    start,
                    end,
                };
                text_byte += c.ch.len_utf8();
                entry
            })
            .collect()
    })
}

/// The source `(byte, utf16)` range of the shaper cluster `start..end` of a
/// transformed segment. A cluster boundary inside one source character's
/// expansion (`ß` → `S`|`S`) keeps that whole character in both clusters.
fn mapped_source_range(
    map: &[SourceChar],
    start: usize,
    end: usize,
) -> ((usize, usize), (usize, usize)) {
    let at = |byte: usize| map.partition_point(|c| c.text_byte < byte);
    let first = at(start);
    let from = map[first].start;
    let index = at(end);
    let to = if index == map.len() {
        map[index - 1].end
    } else if map[index].start == map[index - 1].start {
        map[index].end
    } else {
        map[index].start
    };
    (from, to)
}

fn segment_original_units(chars: &[CharInfo]) -> Option<Vec<u16>> {
    if !chars[0].original {
        return None;
    }
    let mut units = Vec::new();
    for character in chars {
        if let Some(unit) = character.invalid_unit {
            units.push(unit);
        } else {
            units.extend_from_slice(character.ch.encode_utf16(&mut [0; 2]));
        }
    }
    Some(units)
}

/// A zero-width forced-break word (`<br>`): no glyphs, flushes its line.
fn break_word() -> Word {
    Word {
        atom_shift: 0.0,
        spaces: Vec::new(),
        leading_spaces: Vec::new(),
        advance_space: None,
        native_space: None,
        edges: Vec::new(),
        segs: Vec::new(),
        width: 0.0,
        space_after: 0.0,
        atom: None,
        break_after: true,
        emergency: None,
        hyphen: None,
        dictionary_break: false,
        last_word_width: None,
        close_after: 0.0,
        space_level: None,
        atom_level: 0,
    }
}

fn space_width(c: &CharInfo, runs: &[InlineRun]) -> f32 {
    let run = &runs[c.run];
    let cached = run.space_advance.get();
    if !cached.is_nan() {
        return cached;
    }
    let width = run.face.measure(" ", run.font_size, run.letter_spacing);
    run.space_advance.set(width);
    width
}

fn collapsible_space(character: char, capture_sources: bool) -> bool {
    if !capture_sources {
        return character.is_whitespace();
    }
    matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{c}')
}

/// A preserved newline: a forced line break (miaskiewicz/turbo-dom#121 / #166).
fn forced_newline(c: &CharInfo, runs: &[InlineRun]) -> bool {
    c.ch == '\n' && runs[c.run].forced_newlines
}

/// A collapsible space that separates words: its run neither preserves its spaces nor
/// (`nowrap`) keeps them inside the word.
fn separating_space(c: &CharInfo, runs: &[InlineRun], capture_sources: bool) -> bool {
    let run = &runs[c.run];
    collapsible_space(c.ch, capture_sources) && !run.nowrap && !run.preserve_spaces
        || forced_newline(c, runs)
}

/// A `nowrap` run's collapsible space at a word start collapses away instead of
/// opening a word (a white-space-only `nowrap` run renders nothing,
/// miaskiewicz/turbo-dom#122).
fn leading_nowrap_space(c: &CharInfo, runs: &[InlineRun], capture_sources: bool) -> bool {
    let run = &runs[c.run];
    run.nowrap && !run.preserve_spaces && collapsible_space(c.ch, capture_sources)
}

/// A preserved space of a wrapping run (`pre-wrap` / `break-spaces`): the line may
/// break after it.
fn wrapping_preserved_space(c: &CharInfo, runs: &[InlineRun]) -> bool {
    let run = &runs[c.run];
    run.preserve_spaces && !run.nowrap && matches!(c.ch, ' ' | '\t')
}

// Only one homogeneous ASCII run can skip the general break splitter.
fn unsplit_ascii_group(group: &[CharInfo], first: &CharInfo, policy: WordBreaking) -> bool {
    !policy.break_all
        && !policy.emergency
        && policy.auto.is_none()
        && group
            .iter()
            .all(|c| c.ch.is_ascii() && seg_key(c) == seg_key(first))
}

fn push_group_words(
    words: &mut Vec<Word>,
    group: &[CharInfo],
    runs: &[InlineRun],
    space_after: f32,
) {
    let first = &group[0];
    let policy = runs[first.run].word_breaking;
    if unsplit_ascii_group(group, first, policy) {
        let seg = make_seg(group, runs);
        let mut word = break_word();
        word.break_after = false;
        // Preserve the two sums and final addition of marked_word, including signed zero.
        word.width =
            std::iter::once(seg.width).sum::<f32>() + std::iter::empty::<f32>().sum::<f32>();
        word.segs = vec![seg];
        word.space_after = space_after;
        words.push(word);
    } else {
        let items = group.iter().cloned().map(SourceItem::Character).collect();
        words.extend(breakable_words(items, runs, space_after));
    }
}

fn build_words(
    chars: &[CharInfo],
    runs: &[InlineRun],
    capture_sources: bool,
    native_advances: bool,
) -> Vec<Word> {
    // A space is a line-break opportunity only when its run wraps; a `nowrap` run's
    // spaces stay inside the word so its whole text is one unbreakable unit.
    let breakable = |c: &CharInfo| separating_space(c, runs, capture_sources);
    let mut words = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if forced_newline(&chars[i], runs) {
            words.push(break_word());
            i += 1;
            continue;
        }
        if breakable(&chars[i]) || leading_nowrap_space(&chars[i], runs, capture_sources) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && !breakable(&chars[i]) {
            i += 1;
            if wrapping_preserved_space(&chars[i - 1], runs)
                && chars
                    .get(i)
                    .is_none_or(|next| !wrapping_preserved_space(next, runs))
            {
                break;
            }
        }
        let space_after = chars
            .get(i)
            .filter(|c| breakable(c) && !forced_newline(c, runs))
            .map_or(0.0, |c| space_width(c, runs));
        push_group_words(&mut words, &chars[start..i], runs, space_after);
        let spaces = native_word_spaces(&chars[i..], runs, native_advances);
        let last = words.last_mut().expect("a word was pushed");
        last.spaces = spaces;
        last.space_level = chars.get(i).map(|c| c.level);
    }
    words
}

fn native_word_spaces(chars: &[CharInfo], runs: &[InlineRun], enabled: bool) -> Vec<Seg> {
    if !enabled {
        return Vec::new();
    }
    chars
        .iter()
        .take_while(|c| separating_space(c, runs, true) && !forced_newline(c, runs))
        .map(|c| make_seg(std::slice::from_ref(c), runs))
        .collect()
}

#[derive(Clone, Copy)]
struct SourcePolicy {
    capture: bool,
    advances: bool,
}

/// Build words in document order; adjacent runs share a word, while each atom
/// remains unbreakable. Native advance metadata is kept out of PDF callers.
/// A paragraph's words and whether its lines reorder
/// ([`bidi::ParagraphLevels::active`]).
#[derive(Clone)]
struct ParagraphWords {
    words: Vec<Word>,
    bidi: bool,
}

fn build_pieces(
    pieces: &[Piece],
    reg: &FontRegistry,
    diags: &mut Diagnostics,
    policy: SourcePolicy,
    original_units: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
) -> ParagraphWords {
    let levels = bidi::paragraph_levels(pieces);
    let mut words = Vec::new();
    let mut group: Vec<InlineRun> = Vec::new();
    let mut edges: Vec<(usize, InlineEdge)> = Vec::new();
    let mut runs_seen = 0;
    let mut atoms_seen = 0;
    let flush = |group: &mut Vec<InlineRun>,
                 edges: &mut Vec<(usize, InlineEdge)>,
                 diags: &mut Diagnostics,
                 words: &mut Vec<Word>,
                 runs_seen: usize| {
        let first = runs_seen - group.len();
        flush_run_group(
            group,
            edges,
            (reg, diags),
            (
                words,
                &levels.runs[first..runs_seen],
                &levels.paragraph[first..runs_seen],
            ),
            policy,
            original_units,
        );
    };
    for piece in pieces {
        match piece {
            Piece::Run(run) => {
                group.push(run.clone());
                runs_seen += 1;
            }
            Piece::Edge(edge) => edges.push((group.len(), edge.clone())),
            Piece::Atom(atom) => {
                flush(&mut group, &mut edges, diags, &mut words, runs_seen);
                let mut word = atom_word(*atom, 0.0);
                word.atom_level = levels.atoms[atoms_seen];
                atoms_seen += 1;
                words.push(word);
            }
            Piece::NativeAtom(atom, shift) => {
                flush(&mut group, &mut edges, diags, &mut words, runs_seen);
                let mut atom = *atom;
                if matches!(atom.valign, VAlign::Super | VAlign::Sub) {
                    atom.valign = VAlign::Baseline;
                }
                let mut word = atom_word(atom, *shift);
                word.atom_level = levels.atoms[atoms_seen];
                atoms_seen += 1;
                words.push(word);
            }
            Piece::SourceBreak(edge) => {
                flush(&mut group, &mut edges, diags, &mut words, runs_seen);
                let mut word = break_word();
                let mut end = edge.clone();
                end.start = false;
                word.edges = vec![(0, edge.clone()), (0, end)];
                words.push(word);
            }
            Piece::Break => {
                flush(&mut group, &mut edges, diags, &mut words, runs_seen);
                words.push(break_word());
            }
        }
    }
    flush(&mut group, &mut edges, diags, &mut words, runs_seen);
    ParagraphWords {
        words,
        bidi: levels.active,
    }
}

fn atom_word(atom: InlineAtom, shift: f32) -> Word {
    Word {
        atom_shift: shift,
        spaces: Vec::new(),
        leading_spaces: Vec::new(),
        advance_space: None,
        native_space: None,
        edges: Vec::new(),
        segs: Vec::new(),
        width: atom.width + atom.margin_left + atom.margin_right,
        space_after: 0.0,
        atom: Some(atom),
        break_after: false,
        emergency: None,
        hyphen: None,
        dictionary_break: false,
        last_word_width: None,
        close_after: 0.0,
        space_level: None,
        atom_level: 0,
    }
}
/// Flush a run of consecutive text pieces into words (itemize + word-break),
/// clearing the group.
fn flush_run_group(
    group: &mut Vec<InlineRun>,
    edges: &mut Vec<(usize, InlineEdge)>,
    (reg, diags): (&FontRegistry, &mut Diagnostics),
    (out, levels, paragraphs): (&mut Vec<Word>, &[Vec<u8>], &[u8]),
    policy: SourcePolicy,
    original_units: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
) {
    if !group.is_empty() || !edges.is_empty() {
        let native = policy.capture || original_units.is_some();
        let mut chars = flatten_chars(group, reg, diags, native, original_units);
        for c in &mut chars {
            c.level = levels[c.run].get(c.byte_offset).copied().unwrap_or(0);
            c.paragraph = paragraphs[c.run];
        }
        let continue_space = group_leading_space(&chars, group, edges, out, native, policy);
        if edges.is_empty() {
            out.extend(build_words(&chars, group, native, policy.advances));
        } else {
            out.extend(build_marked_words(
                chars,
                group,
                edges,
                native,
                !continue_space,
            ));
        }
        edges.clear();
        group.clear();
    }
}

fn group_leading_space(
    chars: &[CharInfo],
    group: &[InlineRun],
    edges: &[(usize, InlineEdge)],
    out: &mut [Word],
    capture: bool,
    policy: SourcePolicy,
) -> bool {
    if !policy.advances {
        hand_off_leading_space(chars, group, out, capture, false);
        return false;
    }
    let continuation = preceding_inline_content(out);
    if continuation && edges.first().is_none_or(|(at, _)| *at != 0) {
        hand_off_leading_space(chars, group, out, capture, true);
    }
    continuation
}

fn contains_inline_content(word: &Word) -> bool {
    word.atom.is_some() || !word.segs.is_empty()
}
// Empty inline boundaries do not reset whitespace collapse, but forced line
// breaks and an already captured trailing space do.
fn preceding_inline_content(words: &[Word]) -> bool {
    for word in words.iter().rev() {
        if word.break_after || word.space_after != 0.0 {
            return false;
        }
        if contains_inline_content(word) {
            return true;
        }
    }
    false
}

#[derive(Clone)]
enum SourceItem {
    Character(CharInfo),
    Edge(InlineEdge),
}
fn marked_items(
    chars: Vec<CharInfo>,
    runs: &[InlineRun],
    edges: &[(usize, InlineEdge)],
) -> Vec<SourceItem> {
    let mut chars = chars.into_iter().peekable();
    let mut events = edges.iter().peekable();
    let mut items = Vec::new();
    for run in 0..=runs.len() {
        while events.peek().is_some_and(|(at, _)| *at == run) {
            items.push(SourceItem::Edge(events.next().unwrap().1.clone()));
        }
        while chars.peek().is_some_and(|c| c.run == run) {
            items.push(SourceItem::Character(chars.next().unwrap()));
        }
    }
    items
}
struct MarkedWords<'a> {
    words: Vec<Word>,
    current: Vec<SourceItem>,
    in_space: bool,
    /// The last character was a wrapping preserved space: the next other character
    /// opens a new word (a break opportunity, `pre-wrap` / `break-spaces`).
    after_wrap_space: bool,
    runs: &'a [InlineRun],
    native: bool,
}
impl MarkedWords<'_> {
    fn push(&mut self, item: SourceItem) {
        match item {
            SourceItem::Character(c) if forced_newline(&c, self.runs) => {
                if !self.current.is_empty() {
                    self.words.extend(breakable_words(
                        std::mem::take(&mut self.current),
                        self.runs,
                        0.0,
                    ));
                }
                self.words.push(break_word());
                self.in_space = true;
                self.after_wrap_space = false;
            }
            SourceItem::Character(c)
                if separating_space(&c, self.runs, self.native)
                    || self.opens_word() && leading_nowrap_space(&c, self.runs, self.native) =>
            {
                self.after_wrap_space = false;
                self.space(c);
            }
            item => {
                if let SourceItem::Character(c) = &item {
                    let wrap_space = wrapping_preserved_space(c, self.runs);
                    if self.after_wrap_space && !wrap_space {
                        self.words.extend(breakable_words(
                            std::mem::take(&mut self.current),
                            self.runs,
                            0.0,
                        ));
                    }
                    self.after_wrap_space = wrap_space;
                    self.in_space = false;
                }
                self.current.push(item);
            }
        }
    }
    /// No character of the current word yet (edges only).
    fn opens_word(&self) -> bool {
        !self
            .current
            .iter()
            .any(|item| matches!(item, SourceItem::Character(_)))
    }
    #[allow(clippy::needless_pass_by_value)] // signature kept as relocated; borrowing instead changes nothing observable
    fn space(&mut self, c: CharInfo) {
        let width = if self.in_space {
            0.0
        } else {
            space_width(&c, self.runs)
        };
        if !self.current.is_empty() {
            self.words.extend(breakable_words(
                std::mem::take(&mut self.current),
                self.runs,
                width,
            ));
        }
        if let Some(previous) = self.words.last_mut() {
            previous
                .spaces
                .push(make_seg(std::slice::from_ref(&c), self.runs));
            previous.space_level.get_or_insert(c.level);
        }
        self.in_space = true;
    }
    fn finish(mut self) -> Vec<Word> {
        if !self.current.is_empty() {
            self.words
                .extend(breakable_words(self.current, self.runs, 0.0));
        }
        self.words
    }
}
fn build_marked_words(
    chars: Vec<CharInfo>,
    runs: &[InlineRun],
    edges: &[(usize, InlineEdge)],
    native: bool,
    in_space: bool,
) -> Vec<Word> {
    let mut builder = MarkedWords {
        words: Vec::new(),
        current: Vec::new(),
        in_space,
        after_wrap_space: false,
        runs,
        native,
    };
    for item in marked_items(chars, runs, edges) {
        builder.push(item);
    }
    builder.finish()
}
fn push_character(c: CharInfo, chars: &mut Vec<CharInfo>, segs: &mut Vec<Seg>, runs: &[InlineRun]) {
    if chars.first().is_some_and(|old| seg_key(old) != seg_key(&c)) {
        segs.push(make_seg(chars, runs));
        chars.clear();
    }
    chars.push(c);
}
/// A break opportunity inside a word, before character `next` (CSS Text 3 §5).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Opportunity {
    /// `word-break: break-all`, or after a soft hyphen.
    Normal,
    /// `overflow-wrap: break-word | anywhere`: only when the word cannot fit.
    Emergency,
}

fn opportunity(previous: &CharInfo, next: &CharInfo, runs: &[InlineRun]) -> Option<Opportunity> {
    let joins =
        |c: char| crate::text::transform::is_mark(c) || matches!(c, '\u{200c}' | '\u{200d}');
    if joins(next.ch) || joins(previous.ch) || next.ch == '\u{ad}' {
        return None;
    }
    if previous.ch == '\u{ad}' && !runs[previous.run].word_breaking.hyphens_none {
        return Some(Opportunity::Normal);
    }
    let breaking = runs[next.run].word_breaking;
    if breaking.break_all || ideographic_break(previous.ch, next.ch) {
        Some(Opportunity::Normal)
    } else if breaking.emergency {
        Some(Opportunity::Emergency)
    } else {
        None
    }
}

/// A UAX #14 break opportunity between `previous` and `next` beside an ideograph (class
/// ID: CJK breaks between its characters and against Latin, miaskiewicz/turbo-dom#239).
fn ideographic_break(previous: char, next: char) -> bool {
    use unicode_linebreak::{break_property, linebreaks, BreakClass};
    let ideograph = |c: char| break_property(u32::from(c)) == BreakClass::Ideographic;
    if !ideograph(previous) && !ideograph(next) {
        return false;
    }
    let pair: String = [previous, next].iter().collect();
    let found = linebreaks(&pair).any(|(at, _)| at == previous.len_utf8());
    found
}

/// Split `items` (one word's characters and inline edges) at its `kind`
/// opportunities, and for `Normal` also before each character `auto` flags (its
/// dictionary hyphenation points, by character index). A split point sits before
/// the next character, after the edges closing the previous one.
fn split_items(
    items: Vec<SourceItem>,
    runs: &[InlineRun],
    kind: Opportunity,
    auto: &[bool],
) -> Vec<Vec<SourceItem>> {
    let mut parts = vec![Vec::new()];
    let mut previous: Option<CharInfo> = None;
    let mut pending: Vec<SourceItem> = Vec::new();
    let mut index = 0;
    for item in items {
        match item {
            SourceItem::Character(c) => {
                let split = previous.as_ref().is_some_and(|p| {
                    opportunity(p, &c, runs) == Some(kind)
                        || (kind == Opportunity::Normal && auto.get(index) == Some(&true))
                });
                if split {
                    parts.push(Vec::new());
                }
                let part = parts.last_mut().expect("parts is never empty");
                part.append(&mut pending);
                previous = Some(c.clone());
                part.push(SourceItem::Character(c));
                index += 1;
            }
            SourceItem::Edge(edge) if !edge.start => {
                let part = parts.last_mut().expect("parts is never empty");
                part.append(&mut pending);
                part.push(SourceItem::Edge(edge));
            }
            edge @ SourceItem::Edge(_) => pending.push(edge),
        }
    }
    parts
        .last_mut()
        .expect("parts is never empty")
        .append(&mut pending);
    parts
}

/// The dictionary hyphenation points of one source word, by character index (a
/// flag per character: a break may precede it): each maximal run of letters of
/// one inline run (text node) hyphenates on its own under that run's settings, so
/// a break never falls at an inline edge. A word with a soft hyphen breaks only at
/// its soft hyphens (as in Blink).
fn auto_breaks(items: &[SourceItem], runs: &[InlineRun]) -> Vec<bool> {
    if !item_breaking(items, runs).any(|breaking| breaking.auto.is_some()) {
        return Vec::new();
    }
    crate::hot!("layout.inline.auto_breaks");
    let chars: Vec<&CharInfo> = items
        .iter()
        .filter_map(|item| match item {
            SourceItem::Character(c) => Some(c),
            SourceItem::Edge(_) => None,
        })
        .collect();
    let mut out = vec![false; chars.len()];
    if chars.iter().any(|c| c.ch == '\u{ad}') {
        return out;
    }
    let mut start = 0;
    while start < chars.len() {
        let run = chars[start].run;
        let letters: Vec<char> = chars[start..]
            .iter()
            .take_while(|c| c.ch.is_alphabetic() && c.run == run)
            .map(|c| c.ch)
            .collect();
        if let Some(limits) = runs[run].word_breaking.auto {
            for at in hyphenate::word_breaks(&letters, limits) {
                out[start + at] = true;
            }
        }
        start += letters.len().max(1);
    }
    out
}

/// The hyphen a taken break draws after `c`, in the run's own face when it has
/// one (a face without U+00AD, Inter Bold, leaves a soft hyphen itself on a
/// fallback face): U+2010 when the face has it, else `-`.
fn hyphen_glyph(c: &CharInfo, runs: &[InlineRun]) -> (FontFace, char) {
    let primary = &runs[c.run].face;
    let face = [primary, &c.face]
        .into_iter()
        .find(|face| face.has_glyph('\u{2010}') || face.has_glyph('-'))
        .unwrap_or(primary)
        .clone();
    let ch = ['\u{2010}', '-']
        .into_iter()
        .find(|h| face.has_glyph(*h))
        .unwrap_or('-');
    (face, ch)
}

fn source_end(c: &CharInfo) -> (usize, usize) {
    c.source_end.unwrap_or((
        c.byte_offset + c.ch.len_utf8(),
        c.utf16_offset + c.ch.len_utf16(),
    ))
}

/// The hyphen a taken soft hyphen draws, in place of the U+00AD.
fn hyphenated(mut items: Vec<SourceItem>, runs: &[InlineRun]) -> Vec<SourceItem> {
    if let Some(SourceItem::Character(c)) = items
        .iter_mut()
        .rev()
        .find(|item| matches!(item, SourceItem::Character(_)))
    {
        c.source_end = Some(source_end(c));
        (c.face, c.ch) = hyphen_glyph(c, runs);
        c.invalid_unit = None;
    }
    items
}

/// The hyphen a taken dictionary break draws: a glyph after the last character,
/// mapped to the empty source range at its end.
/// A dictionary break falls between two letters of one inline run, so the part
/// before it ends with a character.
fn with_drawn_hyphen(mut items: Vec<SourceItem>, runs: &[InlineRun]) -> Vec<SourceItem> {
    if let Some(SourceItem::Character(last)) = items.last() {
        let end = source_end(last);
        let (face, ch) = hyphen_glyph(last, runs);
        let hyphen = CharInfo {
            byte_offset: end.0,
            utf16_offset: end.1,
            source_end: Some(end),
            ch,
            face,
            invalid_unit: None,
            ..last.clone()
        };
        items.push(SourceItem::Character(hyphen));
    }
    items
}

fn ends_with_soft_hyphen(items: &[SourceItem], runs: &[InlineRun]) -> bool {
    matches!(
        items.iter().rev().find(|item| matches!(item, SourceItem::Character(_))),
        Some(SourceItem::Character(c)) if c.ch == '\u{ad}' && !runs[c.run].word_breaking.hyphens_none
    )
}

fn char_count(items: &[SourceItem]) -> usize {
    items
        .iter()
        .filter(|item| matches!(item, SourceItem::Character(_)))
        .count()
}

/// One source word as placeable words: split at its normal opportunities
/// (`break-all`, soft hyphens, dictionary hyphenation points), each part carrying
/// its `overflow-wrap` split and, before a hyphenating break, its hyphenated form.
/// The last part takes `space_after`.
fn breakable_words(items: Vec<SourceItem>, runs: &[InlineRun], space_after: f32) -> Vec<Word> {
    let auto = auto_breaks(&items, runs);
    let allow_emergency = item_breaking(&items, runs).any(|breaking| breaking.emergency);
    let parts = split_items(items, runs, Opportunity::Normal, &auto);
    let count = parts.len();
    let mut words = Vec::with_capacity(count);
    let mut next_char = 0;
    for (index, part) in parts.into_iter().enumerate() {
        let last = index + 1 == count;
        next_char += char_count(&part);
        let soft = !last && ends_with_soft_hyphen(&part, runs);
        let dictionary = !last && auto.get(next_char) == Some(&true);
        let draw = |items: Vec<SourceItem>| {
            let items = if soft {
                hyphenated(items, runs)
            } else {
                with_drawn_hyphen(items, runs)
            };
            Box::new(marked_word(items, runs, 0.0))
        };
        let hyphenates = soft || dictionary;
        let hyphen = hyphenates.then(|| draw(part.clone()));
        let emergency = emergency_parts(&part, runs, allow_emergency);
        let mut word = marked_word(part, runs, if last { space_after } else { 0.0 });
        word.hyphen = hyphen;
        word.dictionary_break = dictionary;
        if emergency.len() > 1 {
            // Broken at its `overflow-wrap` opportunities, only the last fragment
            // ends at the hyphenating break, so only it may draw the hyphen (#229).
            let fragments = emergency.len();
            word.emergency = Some(
                emergency
                    .into_iter()
                    .enumerate()
                    .map(|(at, items)| {
                        let hyphen =
                            (hyphenates && at + 1 == fragments).then(|| draw(items.clone()));
                        let mut fragment = marked_word(items, runs, 0.0);
                        fragment.hyphen = hyphen;
                        fragment
                    })
                    .collect(),
            );
        }
        words.push(word);
    }
    words
}

// Inspect this word's runs only; scanning the paragraph's full run list for
// every word would become quadratic for documents with many styled spans.
fn item_breaking<'a>(
    items: &'a [SourceItem],
    runs: &'a [InlineRun],
) -> impl Iterator<Item = WordBreaking> + 'a {
    items.iter().filter_map(|item| match item {
        SourceItem::Character(c) => Some(runs[c.run].word_breaking),
        SourceItem::Edge(_) => None,
    })
}

fn emergency_parts(
    items: &[SourceItem],
    runs: &[InlineRun],
    enabled: bool,
) -> Vec<Vec<SourceItem>> {
    if !enabled {
        return Vec::new();
    }
    crate::hot!("layout.inline.emergency_split");
    split_items(items.to_vec(), runs, Opportunity::Emergency, &[])
}

fn marked_word(items: Vec<SourceItem>, runs: &[InlineRun], space_after: f32) -> Word {
    let mut segs = Vec::new();
    let mut edges = Vec::new();
    let mut chars = Vec::new();
    for item in items {
        match item {
            SourceItem::Edge(edge) => {
                if !chars.is_empty() {
                    segs.push(make_seg(&chars, runs));
                    chars.clear();
                }
                edges.push((segs.len(), edge));
            }
            SourceItem::Character(c) => push_character(c, &mut chars, &mut segs, runs),
        }
    }
    if !chars.is_empty() {
        segs.push(make_seg(&chars, runs));
    }
    let width = segs.iter().map(|s| s.width).sum::<f32>()
        + edges.iter().map(|(_, e)| e.advance).sum::<f32>();
    Word {
        atom_shift: 0.0,
        spaces: Vec::new(),
        leading_spaces: Vec::new(),
        advance_space: None,
        native_space: None,
        segs,
        edges,
        width,
        space_after,
        atom: None,
        break_after: false,
        emergency: None,
        hyphen: None,
        dictionary_break: false,
        last_word_width: None,
        close_after: 0.0,
        space_level: None,
        atom_level: 0,
    }
}

/// Whitespace that opens a text group directly follows a preceding word —
/// typically an atom (`<span-ib> <span-ib>`) whose own `space_after` is 0, or an
/// atom before text (`<img> caption`). `build_words` drops leading whitespace, so
/// hand its collapsed space to that preceding word; otherwise the ~4px
/// inter-inline-block gap a browser paints would vanish.
fn hand_off_leading_space(
    chars: &[CharInfo],
    group: &[InlineRun],
    out: &mut [Word],
    capture_sources: bool,
    native_advances: bool,
) {
    let (Some(first), Some(last)) = (chars.first(), out.last_mut()) else {
        return;
    };
    let breakable =
        separating_space(first, group, capture_sources) && !forced_newline(first, group);
    if breakable && last.space_after == 0.0 {
        last.space_after = space_width(first, group);
        last.space_level = Some(first.level);
        if native_advances {
            last.advance_space = Some(make_seg(std::slice::from_ref(first), group));
            last.spaces.extend(
                chars
                    .iter()
                    .take_while(|c| {
                        separating_space(c, group, capture_sources) && !forced_newline(c, group)
                    })
                    .map(|c| make_seg(std::slice::from_ref(c), group)),
            );
        }
    }
}

// --------------------------------------------------------------------------
// line breaking
// --------------------------------------------------------------------------

/// A line region query: given a line's top (relative to the paragraph origin),
/// return the `(indent, available_width)` the floats in the current BFC leave
/// free for that line. The default (no floats) is `(0, max_width)` for every y.
pub type LineRegion<'a> = &'a dyn Fn(f32) -> (f32, f32);

fn opening_space_only(word: &Word) -> bool {
    word.width == 0.0 && word.atom.is_none() && word.segs.is_empty() && opening_edges(&word.edges)
}
fn opening_edges(edges: &[(usize, InlineEdge)]) -> bool {
    !edges.is_empty() && edges.iter().all(|(_, edge)| edge.start)
}
fn atom_source_prefix(previous: &Word, next: &Word) -> bool {
    previous.atom.is_some()
        && previous
            .native_space
            .is_some_and(|(source, _)| next.segs.first().is_some_and(|seg| seg.node_id == source))
}
fn wrapped_source_spaces(previous: &mut Word, next: &Word) -> Vec<Seg> {
    if opening_space_only(previous) || atom_source_prefix(previous, next) {
        return std::mem::take(&mut previous.spaces);
    }
    if wrapped_extra_spaces(previous, next) {
        // The first separator retains the preceding line's end affinity; extra
        // collapsed units map to the next line's start, retaining their source IDs.
        return previous.spaces.split_off(1);
    }
    Vec::new()
}
fn wrapped_extra_spaces(previous: &Word, next: &Word) -> bool {
    previous.spaces.len() > 1
        && !previous.segs.is_empty()
        && previous
            .spaces
            .first()
            .zip(next.segs.first())
            .is_some_and(|(space, next)| space.node_id == next.node_id)
}
/// Running state of line breaking: the accumulated `cur` words, the current line
/// `y`, the float region `(indent, lw)` at that y, and the pen `x`. Threads `y`
/// top-down so each line's available width is queried from `region` at its own
/// vertical position — text wraps in the narrow column beside a float, then widens
/// once past its bottom — and flushes eagerly at a forced break (`<br>`).
/// The device scales of a line policy (miaskiewicz/turbo-dom#246): `advances` adds
/// text advances in Chrome's 1/64px `LayoutUnit`s ([`inline_advances`]), `metrics`
/// rounds font metrics and baselines natively. The native HTML path sets both; the
/// static (PDF / screenshot) path sets only the advances, so its glyphs land where
/// Chrome's do while its line box model keeps its own metrics.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct NativeScale {
    pub metrics: Option<f32>,
    pub advances: Option<f32>,
}

impl NativeScale {
    const NONE: NativeScale = NativeScale {
        metrics: None,
        advances: None,
    };

    /// Both scales (the native HTML path).
    pub(crate) fn both(scale: Option<f32>) -> NativeScale {
        NativeScale {
            metrics: scale,
            advances: scale,
        }
    }

    /// 1/64px advances at device scale 1 with the legacy metrics (the static path).
    const STATIC: NativeScale = NativeScale {
        metrics: None,
        advances: Some(1.0),
    };
}

struct Placer<'a> {
    align: Align,
    region: LineRegion<'a>,
    /// The block's line-box strut height — the minimum height of every line box,
    /// so an empty line (from consecutive `<br>`) is exactly one strut tall.
    strut: f32,
    capture_sources: bool,
    width_only: bool,
    html_font_metrics: bool,
    html_font_scale: Option<f32>,
    advance_scale: Option<f32>,
    advances: Option<inline_advances::Cursor>,
    strut_metrics: Option<(f32, f32)>,
    /// Lines align on the central baseline (see [`NativeLineOptions::central`]).
    central: bool,
    /// Quirks mode (see [`NativeLineOptions::quirk_roots`]).
    quirk_roots: Option<&'a std::collections::HashSet<NodeId>>,
    /// The paragraph's lines reorder (UAX #9).
    bidi: bool,
    first_indent: f32,
    clearance: Option<&'a dyn Fn(f32, f32) -> f32>,
    out: Vec<SourceLine>,
    cur: Vec<Word>,
    open_edges: Vec<InlineEdge>,
    /// The cloned boxes a forced break closed, reopened by the next word.
    reopen: Vec<InlineEdge>,
    /// Whether any placed word carried a `box-decoration-break: clone` edge.
    any_clone: bool,
    y: f32,
    indent: f32,
    lw: f32,
    x: f32,
}

impl<'a> Placer<'a> {
    fn new(
        align: Align,
        region: LineRegion<'a>,
        strut: f32,
        policy: (bool, bool, NativeScale),
    ) -> Self {
        let (capture_sources, html_font_metrics, scales) = policy;
        let (indent, lw) = region(0.0);
        Placer {
            align,
            region,
            strut,
            capture_sources,
            width_only: false,
            html_font_metrics,
            html_font_scale: scales.metrics,
            advance_scale: scales.advances,
            advances: scales
                .advances
                .map(|scale| inline_advances::Cursor::new(scale, 0.0)),
            strut_metrics: None,
            central: false,
            quirk_roots: None,
            bidi: false,
            first_indent: 0.0,
            clearance: None,
            out: Vec::new(),
            cur: Vec::new(),
            open_edges: Vec::new(),
            reopen: Vec::new(),
            any_clone: false,
            y: 0.0,
            indent,
            lw,
            x: 0.0,
        }
    }

    /// The strut a line of `words` takes: in quirks mode only a line holding text or a
    /// `<br>` directly in the block gets it, any other line starts from nothing (the
    /// line height quirk; Chrome 156, miaskiewicz/turbo-dom#190).
    fn line_strut(&self, words: &[Word]) -> Option<(f32, f32)> {
        let Some(roots) = self.quirk_roots else {
            return self.strut_metrics;
        };
        let rooted = words.iter().any(|word| {
            word.segs.iter().any(|seg| roots.contains(&seg.node_id))
                || word
                    .edges
                    .iter()
                    .any(|(_, edge)| roots.contains(&edge.node_id))
        });
        if rooted {
            self.strut_metrics
        } else {
            self.strut_metrics.map(|_| (0.0, 0.0))
        }
    }

    /// Place the accumulated words into a line at the current `y`, advance `y` by
    /// its height, and re-query the float region for the next line.
    fn flush(&mut self) {
        if self.cur.is_empty() {
            return;
        }
        let current = std::mem::take(&mut self.cur);
        let strut_metrics = self.line_strut(&current);
        let mut next_open = self.open_edges.clone();
        for word in &current {
            for (_, edge) in &word.edges {
                if edge.start {
                    next_open.push(edge.clone());
                } else {
                    next_open.retain(|open| open.node_id != edge.node_id);
                }
            }
        }
        let mut line = if self.width_only {
            measured_line(&current, self.advance_scale)
        } else {
            place_line(
                current,
                self.lw,
                self.align,
                self.strut,
                &self.open_edges,
                (
                    strut_metrics.map(|metrics| (metrics, self.central)),
                    self.bidi,
                ),
                (
                    self.capture_sources,
                    self.html_font_metrics,
                    NativeScale {
                        metrics: self.html_font_scale,
                        advances: self.advance_scale,
                    },
                ),
            )
        };
        self.open_edges = next_open;
        line.line.top = self.y;
        line.line.indent = self.indent;
        self.y += line.line.height;
        self.out.push(line);
        (self.indent, self.lw) = (self.region)(self.y);
        self.x = 0.0;
        self.advances = self
            .advance_scale
            .map(|scale| inline_advances::Cursor::new(scale, 0.0));
    }

    /// Add one word: wrap first if it no longer fits, then flush after it if it is
    /// a forced break (so a `<br>` ends its line and the next word starts below).
    fn add(&mut self, mut word: Word) {
        let reopen = std::mem::take(&mut self.reopen);
        reopen_clones(&mut word, &reopen);
        if self.attach_trailing_close(&word) {
            return;
        }
        if word
            .last_word_width
            .is_some_and(|width| !self.cur.is_empty() && self.x + width > self.lw)
        {
            self.wrap_before(&mut word);
        }
        if let Some(parts) = word.emergency.take() {
            return self.add_breakable(word, parts);
        }
        // A word ending at a soft hyphen fits only with the hyphen it may draw.
        if self.needs_wrap(word.hyphen.as_deref().unwrap_or(&word), word.close_after) {
            self.wrap_before(&mut word);
        }
        self.place(word);
    }

    /// End the current line before `word`: the last word draws its soft hyphen,
    /// and the wrapped spaces move to `word`.
    fn wrap_before(&mut self, word: &mut Word) {
        if let Some(last) = self.cur.last_mut() {
            if let Some(hyphen) = last.hyphen.take() {
                *last = *hyphen;
            }
        }
        word.leading_spaces = self.wrapped_leading_spaces(word);
        let cloned = self.cloned_open();
        if let Some(last) = self.cur.last_mut() {
            close_clones(last, &cloned);
        }
        self.flush();
        reopen_clones(word, &cloned);
    }

    /// The `box-decoration-break: clone` boxes open after the current line's words,
    /// outermost first (miaskiewicz/turbo-dom#244). Read only where a line ends (a wrap
    /// or a forced break), so a line's words are scanned once (R2 review #6). Until a
    /// cloned edge is seen there is nothing to track.
    fn cloned_open(&self) -> Vec<InlineEdge> {
        let mut open: Vec<InlineEdge> = self
            .open_edges
            .iter()
            .filter(|edge| edge.clone_advance.is_some())
            .cloned()
            .collect();
        if self.any_clone {
            for word in &self.cur {
                apply_clone_edges(&mut open, word);
            }
        }
        open
    }

    /// A word with `overflow-wrap` opportunities: placed whole when it fits a line
    /// (after wrapping, if need be), else broken at them (miaskiewicz/turbo-dom#212).
    fn add_breakable(&mut self, mut word: Word, mut parts: Vec<Word>) {
        // A word ending at a hyphenating break fits only with the hyphen it may draw.
        if self.needs_wrap(word.hyphen.as_deref().unwrap_or(&word), word.close_after) {
            self.wrap_before(&mut word);
        }
        let width = word
            .hyphen
            .as_deref()
            .map_or(word.width, |hyphen| hyphen.width);
        if self.x + width <= self.lw || parts.len() < 2 {
            return self.place(word);
        }
        let first = parts.first_mut().expect("at least two parts");
        first.leading_spaces = std::mem::take(&mut word.leading_spaces);
        first.atom_shift = word.atom_shift;
        let last = parts.last_mut().expect("at least two parts");
        last.spaces = std::mem::take(&mut word.spaces);
        last.advance_space = word.advance_space.take();
        last.native_space = word.native_space.take();
        last.space_after = word.space_after;
        last.space_level = word.space_level;
        last.break_after = word.break_after;
        last.close_after = word.close_after;
        for part in parts {
            self.add(part);
        }
    }

    fn place(&mut self, word: Word) {
        let width = self.advance_scale.map_or(word.width, |scale| {
            inline_advances::Cursor::new(scale, 0.0).candidate_width(&word)
        });
        self.avoid_floats(width);
        let forced = word.break_after;
        self.x += word.width + word.space_after;
        if let Some(advances) = &mut self.advances {
            advances.word(&word);
            advances.space(&word);
        }
        self.any_clone |= word.edges.iter().any(|(_, e)| e.clone_advance.is_some());
        self.cur.push(word);
        if forced {
            // A forced break ends a cloned box's fragment like a soft wrap does.
            let cloned = self.cloned_open();
            if let Some(last) = self.cur.last_mut() {
                close_clones(last, &cloned);
            }
            self.flush();
            self.reopen = cloned;
        }
    }

    fn wrapped_leading_spaces(&mut self, next: &Word) -> Vec<Seg> {
        if self.html_font_scale.is_none() {
            return Vec::new();
        }
        let last = self
            .cur
            .last_mut()
            .expect("wrapping requires existing line content");
        wrapped_source_spaces(last, next)
    }

    fn attach_trailing_close(&mut self, word: &Word) -> bool {
        if !self.cur.is_empty() || !closing_only(word) {
            return false;
        }
        let Some(last) = self.out.last_mut() else {
            return false;
        };
        let mut x = last.line.inline_origin + last.line.width;
        for (_, edge) in &word.edges {
            last.line.inline_edges.push(PlacedInlineEdge {
                edge: edge.clone(),
                x,
                decorated: true,
            });
            x += edge.advance;
            self.open_edges.retain(|open| open.node_id != edge.node_id);
        }
        last.line.width = x - last.line.inline_origin;
        true
    }
    /// Whether `word`, with the end edges `close_after` glued to it, breaks to a new
    /// line. The end edges of cloned boxes still open after it repeat on this line but
    /// take no room in the break (Chrome 156: paint fixtures `inline-clone-reserve*`,
    /// the edge overflows the line).
    fn needs_wrap(&mut self, word: &Word, close_after: f32) -> bool {
        if !self.html_font_metrics {
            if self.cur.is_empty() {
                return false;
            }
            // Fit with the advances a shrink-to-fit width is measured with (the cursor
            // carries the kerning pairs across spaces), so a box sized to its own text
            // does not wrap it: Arial's space+`A` pair made "Inner A" in a float or a
            // nested table cell wrap at 10px and 17px.
            let width = self
                .advances
                .as_ref()
                .map_or(self.x + word.width, |advances| {
                    advances.candidate_width(word)
                });
            return width + close_after > self.lw;
        }
        let width = close_after
            + self
                .advances
                .as_ref()
                .map_or(self.x + word.width, |advances| {
                    advances.candidate_width(word)
                });
        word.width > 0.0
            && width > self.lw
            && self
                .cur
                .iter()
                .any(|previous| previous.width > 0.0 || previous.atom.is_some())
    }
    fn avoid_floats(&mut self, width: f32) {
        if !self.cur.is_empty() {
            return;
        }
        let Some(clearance) = self.clearance else {
            return;
        };
        let indent = if self.out.is_empty() {
            self.first_indent
        } else {
            0.0
        };
        self.y = clearance(self.y, width + indent);
        (self.indent, self.lw) = (self.region)(self.y);
        self.indent += indent;
        self.lw -= indent;
    }

    fn finish(mut self) -> Vec<SourceLine> {
        self.flush();
        self.out
    }
}

fn closing_only(word: &Word) -> bool {
    !word.edges.is_empty()
        && word.segs.is_empty()
        && word.spaces.is_empty()
        && word.edges.iter().all(|(_, edge)| !edge.start)
}
/// Glue to each word the end edges of the closing-only words right after it (no
/// space or forced break between): [`Word::close_after`].
fn mark_closing_edges(words: &mut [Word]) {
    for at in (1..words.len()).rev() {
        let (before, after) = words.split_at_mut(at);
        let (word, next) = (&mut before[at - 1], &after[0]);
        if closing_only(next) && word.spaces.is_empty() && !word.break_after {
            word.close_after = next.width + next.close_after;
        }
    }
}

/// Mark the paragraph's last source word when it has dictionary hyphenation
/// points: its first part carries the whole word's width
/// ([`Word::last_word_width`]).
fn mark_last_word(words: &mut [Word]) {
    let Some(end) = words.iter().rposition(contains_inline_content) else {
        return;
    };
    let start = words[..end]
        .iter()
        .rposition(|word| !word.dictionary_break)
        .map_or(0, |at| at + 1);
    if start < end {
        words[start].last_word_width = Some(words[start..=end].iter().map(|w| w.width).sum());
    }
}

/// Break `words` into placed lines via a [`Placer`].
fn wrap_and_place(
    paragraph: ParagraphWords,
    align: Align,
    region: LineRegion,
    strut: f32,
    policy: (bool, bool, NativeScale),
) -> Vec<SourceLine> {
    wrap_and_place_mode(paragraph, align, region, strut, policy, false)
}

fn wrap_and_place_mode(
    paragraph: ParagraphWords,
    align: Align,
    region: LineRegion,
    strut: f32,
    policy: (bool, bool, NativeScale),
    width_only: bool,
) -> Vec<SourceLine> {
    let ParagraphWords { mut words, bidi } = paragraph;
    let mut placer = Placer::new(align, region, strut, policy);
    placer.width_only = width_only;
    placer.bidi = bidi;
    mark_last_word(&mut words);
    mark_closing_edges(&mut words);
    for word in words {
        placer.add(word);
    }
    placer.finish()
}

// --------------------------------------------------------------------------
// line placement & metrics
// --------------------------------------------------------------------------

fn valign_shift(v: VAlign, size: f32) -> f32 {
    match v {
        VAlign::Super => size * 0.33,
        VAlign::Sub => -size * 0.2,
        _ => 0.0,
    }
}

fn align_offset(align: Align, width: f32, max_width: f32) -> f32 {
    match align {
        Align::Left | Align::Justify => 0.0,
        Align::Right => (max_width - width).max(0.0),
        Align::Center => ((max_width - width) / 2.0).max(0.0),
    }
}

struct Metrics {
    ascent: f32,
    descent: f32,
    height: f32,
}

// Source pins and the Chromium leading-policy attribution are recorded in
// text/html-font-metrics-provenance.json. Quantize actual font metrics before
// placement so physical-scale geometry never rewrites returned rectangles.
fn source_font_metrics(seg: &Seg, scale: Option<f32>) -> crate::text::HtmlFontMetrics {
    scaled_html_metrics(&seg.primary_face, seg.font_size, scale)
}

/// Resolve [`crate::FontFace::html_metrics`] for native text placement at an optional
/// physical scale. The face is read at the device-scaled size and divided back to CSS
/// pixels so its ascent/descent land on the device-pixel grid (Blink's per-device-pixel
/// rounding, `AscentDescentWithHacks`; `WebMetrics::px` for an `@font-face` face). At
/// DPR 2 this gives Chrome's half-CSS-px web-font content box too — the inline y the
/// live `cssom_view` reads then matches `getBoundingClientRect()` / `getClientRects()`
/// (miaskiewicz/turbo-dom#386, follow-up to #377).
pub(super) fn scaled_html_metrics(
    face: &crate::FontFace,
    font_size: f32,
    scale: Option<f32>,
) -> crate::text::HtmlFontMetrics {
    let scale = scale.unwrap_or(1.0);
    let m = face.html_metrics(font_size * scale);
    crate::text::HtmlFontMetrics {
        ascent: m.ascent / scale,
        descent: m.descent / scale,
        line_gap: m.line_gap / scale,
    }
}

fn fold_seg_metrics(seg: &Seg, m: &mut Metrics, capture_sources: bool, scale: Option<f32>) {
    let shift = valign_shift(seg.valign, seg.font_size);
    let (ascent, descent, normal) = if capture_sources {
        let metrics = source_font_metrics(seg, scale);
        (
            metrics.ascent,
            metrics.descent,
            metrics.ascent + metrics.descent + metrics.line_gap,
        )
    } else {
        (
            seg.face.ascent_px(seg.font_size),
            seg.face.descent_px(seg.font_size),
            seg.face.line_height_px(seg.font_size),
        )
    };
    m.ascent = m.ascent.max(ascent + shift);
    m.descent = m.descent.max(descent - shift);
    let lh = seg.line_height.unwrap_or(normal);
    m.height = m.height.max(lh);
}

/// Fold an atom's contribution into the line metrics. A baseline-aligned atom sits
/// with its bottom on the baseline (the CSS default for a replaced/empty
/// inline-block), so it contributes its full height as ascent and grows the line
/// above the baseline. A `top`/`bottom` atom is placed against the line box edges
/// instead, so it only grows the line's total height — folding it into `ascent`
/// would shove the baseline (and every other item) down under a tall top box.
fn fold_atom_metrics(atom: &InlineAtom, m: &mut Metrics) {
    let outer = atom.outer_height();
    if matches!(atom.valign, VAlign::Top | VAlign::Bottom) {
        m.height = m.height.max(outer);
    } else {
        m.ascent = m.ascent.max(atom.ascent());
        m.descent = m.descent.max(outer - atom.ascent());
        m.height = m.height.max(outer);
    }
}

/// The line-box metrics: the block `strut` seeds the height (so an empty line — a
/// `<br><br>` gap — is exactly one strut tall), then each word's text segments and
/// atoms grow it. An explicit line-height permits negative leading and overlapping
/// glyph font boxes.
pub(super) fn native_font_height(
    ascent: f32,
    descent: f32,
    line_height: f32,
    shift: f32,
    scale: f32,
) -> (f32, f32) {
    let line_height = super::value::html_used_value(line_height, Some(scale));
    let extra = line_height - ascent - descent;
    let units = (extra * scale * 64.0).round() as i64;
    let above = (units / 2).div_euclid(64) as f32 / scale;
    (ascent + above + shift, descent + extra - above - shift)
}
/// A native line's strut metrics and whether it aligns on the central baseline.
type NativeStrut = ((f32, f32), bool);

/// A font's `(ascent, descent)` about the ideographic central baseline: the height
/// splits in half in layout units (Blink's `FontMetrics::FixedAscent/FixedDescent`
/// for `kIdeographicBaseline`: descent `height / 2`, ascent the rest).
pub(super) fn central_metrics(ascent: f32, descent: f32, scale: f32) -> (f32, f32) {
    let units = scale * 64.0;
    let height = ((ascent + descent) * units).round();
    let below = (height / 2.0).floor();
    ((height - below) / units, below / units)
}

/// `(ascent, descent)` about the line's baseline: central when `central`.
fn baseline_metrics(ascent: f32, descent: f32, central: bool, scale: f32) -> (f32, f32) {
    if central {
        central_metrics(ascent, descent, scale)
    } else {
        (ascent, descent)
    }
}

fn native_line_metrics(
    words: &[Word],
    open: &[InlineEdge],
    strut: (f32, f32),
    scale: (Option<f32>, bool),
) -> Metrics {
    let mut metrics = Metrics {
        ascent: strut.0,
        descent: strut.1,
        height: 0.0,
    };
    for edge in open {
        fold_native_edge(edge, &mut metrics, scale);
    }
    for word in words {
        fold_native_word(word, &mut metrics, scale);
    }
    metrics.height = metrics.height.max(metrics.ascent + metrics.descent);
    metrics
}
fn fold_native_word(word: &Word, metrics: &mut Metrics, (scale, central): (Option<f32>, bool)) {
    for (_, edge) in &word.edges {
        fold_native_edge(edge, metrics, (scale, central));
    }
    for seg in &word.segs {
        let font = source_font_metrics(seg, scale);
        let lh = seg
            .line_height
            .unwrap_or(font.ascent + font.descent + font.line_gap);
        let (ascent, descent) =
            baseline_metrics(font.ascent, font.descent, central, scale.unwrap_or(1.0));
        unite_native(
            metrics,
            native_font_height(
                ascent,
                descent,
                lh,
                seg.baseline_shift.unwrap_or_default(),
                scale.unwrap_or(1.0),
            ),
        );
    }
    if let Some(atom) = word.atom {
        fold_native_atom(&atom, word.atom_shift, metrics);
    }
}
fn fold_native_atom(atom: &InlineAtom, shift: f32, metrics: &mut Metrics) {
    if matches!(atom.valign, VAlign::Top | VAlign::Bottom | VAlign::Middle) {
        fold_atom_metrics(atom, metrics);
        return;
    }
    metrics.ascent = metrics.ascent.max(atom.ascent() + shift);
    metrics.descent = metrics
        .descent
        .max(atom.outer_height() - atom.ascent() - shift);
}
fn fold_native_edge(
    edge: &InlineEdge,
    metrics: &mut Metrics,
    (scale, central): (Option<f32>, bool),
) {
    if !edge.contributes_metrics {
        return;
    }
    let scale_f = scale.unwrap_or(1.0);
    let font = scaled_html_metrics(&edge.face, edge.font_size, scale);
    let lh = edge
        .line_height
        .unwrap_or(font.ascent + font.descent + font.line_gap);
    let (ascent, descent) = baseline_metrics(font.ascent, font.descent, central, scale_f);
    unite_native(
        metrics,
        native_font_height(ascent, descent, lh, edge.baseline_shift, scale_f),
    );
}
fn unite_native(metrics: &mut Metrics, height: (f32, f32)) {
    metrics.ascent = metrics.ascent.max(height.0);
    metrics.descent = metrics.descent.max(height.1);
}
fn apply_baselines(words: &mut [Word], baselines: &std::collections::HashMap<NodeId, f32>) {
    for word in words {
        for (_, edge) in &mut word.edges {
            edge.baseline_shift = baselines.get(&edge.node_id).copied().unwrap_or_default();
        }
        apply_run_baselines(word, baselines);
        let alternatives = word.emergency.iter_mut().flatten();
        for alternative in alternatives.chain(word.hyphen.as_deref_mut()) {
            apply_baselines(std::slice::from_mut(alternative), baselines);
        }
    }
}
fn apply_run_baselines(word: &mut Word, baselines: &std::collections::HashMap<NodeId, f32>) {
    for seg in word.segs.iter_mut().chain(word.spaces.iter_mut()) {
        seg.baseline_shift = baselines.get(&seg.node_id).copied();
    }
}

fn line_metrics(
    words: &[Word],
    strut: f32,
    capture_sources: bool,
    scale: Option<f32>,
    open_edges: &[InlineEdge],
) -> Metrics {
    let mut m = Metrics {
        ascent: 0.0,
        descent: 0.0,
        height: strut,
    };
    for edge in open_edges {
        fold_edge_metrics(edge, &mut m, scale);
    }
    for word in words {
        fold_word_metrics(word, &mut m, capture_sources, scale);
    }
    finish_line_height(&mut m, words);
    m
}

fn fold_word_metrics(word: &Word, m: &mut Metrics, capture_sources: bool, scale: Option<f32>) {
    for (_, edge) in &word.edges {
        fold_edge_metrics(edge, m, scale);
    }
    for seg in &word.segs {
        fold_seg_metrics(seg, m, capture_sources, scale);
    }
    if let Some(atom) = word.atom {
        fold_atom_metrics(&atom, m);
    }
}
fn fold_edge_metrics(edge: &InlineEdge, m: &mut Metrics, scale: Option<f32>) {
    if !edge.contributes_metrics {
        return;
    }
    let font = scaled_html_metrics(&edge.face, edge.font_size, scale);
    let shift = valign_shift(edge.valign, edge.font_size);
    m.ascent = m.ascent.max(font.ascent + shift);
    m.descent = m.descent.max(font.descent - shift);
    m.height = m.height.max(
        edge.line_height
            .unwrap_or(font.ascent + font.descent + font.line_gap),
    );
}

/// A line of text is exactly its used `line-height` tall, even below the font's content
/// area (negative leading: adjacent lines' glyphs overlap, like Chrome; #178). Only a line
/// holding an atom keeps the ascent/descent floor its baseline placement relies on.
fn finish_line_height(metrics: &mut Metrics, words: &[Word]) {
    if words.iter().any(|word| word.atom.is_some()) {
        metrics.height = metrics.height.max(metrics.ascent + metrics.descent);
    }
}

fn line_used_width(words: &[Word]) -> f32 {
    let mut w = 0.0;
    for (i, word) in words.iter().enumerate() {
        w += word.width;
        if i + 1 < words.len() {
            w += word.space_after;
        }
    }
    w
}

/// The direction the segment was shaped in: its bidi level's, or (original UTF-16
/// units) the shaper's own guess.
fn source_shaper_is_rtl(seg: &Seg, enabled: bool) -> bool {
    if !enabled {
        return false;
    }
    if seg.original_units.is_none() {
        return seg.level % 2 == 1;
    }
    crate::text::guessed_rtl(&seg.text)
}

/// A native HTML segment's glyph advances (`native_text_advance::advances`), with the
/// kerning Chrome's whole-item shaping puts across the spaces around it on its logically
/// last and first glyphs (`inline_advances::prepare`).
fn native_seg_advances(seg: &Seg, shaped: &[crate::text::ShapedGlyph], device: f32) -> Vec<f64> {
    if seg.upright {
        let ends: Vec<bool> = crate::text::cluster_ends(shaped).collect();
        let advance = upright_advance(&seg.face, seg.font_size);
        return ends
            .into_iter()
            .map(|end| {
                if end {
                    f64::from(advance + seg.letter_spacing)
                } else {
                    0.0
                }
            })
            .collect();
    }
    let mut advances = native_text_advance::advances(
        &seg.face,
        (seg.font_size, device),
        shaped,
        seg.letter_spacing,
    );
    let logical = |pick: fn(u32, u32) -> bool| {
        (0..shaped.len()).reduce(|best, i| {
            if pick(shaped[i].cluster, shaped[best].cluster) {
                i
            } else {
                best
            }
        })
    };
    if let Some(last) = logical(|a, b| a >= b) {
        advances[last] += seg.trailing_kern;
    }
    if let Some(first) = logical(|a, b| a < b) {
        advances[first] += seg.leading_kern;
    }
    advances
}

fn glyph_advance(
    seg: &Seg,
    scale: f32,
    x_advance: i32,
    cluster_end: bool,
    letter_spacing: f32,
) -> f32 {
    if seg.upright {
        if cluster_end {
            upright_advance(&seg.face, seg.font_size) + letter_spacing
        } else {
            0.0
        }
    } else {
        scale * x_advance as f32 + letter_spacing
    }
}

fn build_source_maps(
    seg: &Seg,
    shaped: &[crate::text::ShapedGlyph],
) -> (Vec<usize>, Vec<(usize, usize)>) {
    let mut boundaries: Vec<_> = shaped.iter().map(|glyph| glyph.cluster as usize).collect();
    boundaries.push(seg.text.len());
    boundaries.sort_unstable();
    boundaries.dedup();
    let mut offset = 0;
    let mut utf16: Vec<_> = seg
        .text
        .char_indices()
        .map(|(byte, character)| {
            let result = (byte, offset);
            offset += character.len_utf16();
            result
        })
        .collect();
    utf16.push((seg.text.len(), offset));
    (boundaries, utf16)
}

fn shape_seg(seg: &Seg, pen_x: f32, baseline: f32, policy: (bool, bool, NativeScale)) -> SourceRun {
    let (capture_sources, html_font_metrics, scales) = policy;
    let (html_font_scale, advance_scale) = (scales.metrics, scales.advances);
    let scale = seg.face.scale(seg.font_size);
    let shift = seg
        .baseline_shift
        .unwrap_or_else(|| valign_shift(seg.valign, seg.font_size));
    let seg_baseline = baseline - shift;
    let mut glyphs = Vec::new();
    let mut clusters = Vec::new();
    let mut x = pen_x;
    let mut native_x = f64::from(pen_x);
    let shaped = seg.original_units.as_deref().map_or_else(
        || seg.face.shape_in_shared(&seg.text, seg.level % 2 == 1),
        |units| seg.face.shape_original_utf16(units),
    );
    let right_to_left = source_shaper_is_rtl(seg, capture_sources);
    let mut text_ranges = ClusterTexts::new(&shaped);
    let (boundaries, utf16) = if capture_sources {
        build_source_maps(seg, &shaped)
    } else {
        (Vec::new(), Vec::new())
    };
    let ends: Vec<bool> = crate::text::cluster_ends(&shaped).collect();
    let native = advance_scale.map(|device| native_seg_advances(seg, &shaped, device));
    for (index, (g, cluster_end)) in shaped.iter().copied().zip(ends).enumerate() {
        let letter_spacing = if cluster_end { seg.letter_spacing } else { 0.0 };
        let ordinary_advance = glyph_advance(seg, scale, g.x_advance, cluster_end, letter_spacing);
        let native_advance = native
            .as_ref()
            .map_or(f64::from(ordinary_advance), |advances| advances[index]);
        let advance = advance_scale.map_or(ordinary_advance, |_| native_advance as f32);
        let position = advance_scale.map_or(x, |_| native_x as f32);
        if capture_sources {
            let start = g.cluster as usize;
            let end = boundaries[boundaries
                .binary_search(&start)
                .expect("shaper cluster exists")
                + 1];
            let offset = |byte| {
                utf16[utf16
                    .binary_search_by_key(&byte, |value| value.0)
                    .expect("shaper cluster is a character boundary")]
                .1
            };
            let ((byte_start, utf16_start), (byte_end, utf16_end)) =
                seg.source_map.as_deref().map_or_else(
                    || {
                        (
                            (seg.source_bytes + start, seg.source_utf16 + offset(start)),
                            (seg.source_bytes + end, seg.source_utf16 + offset(end)),
                        )
                    },
                    |map| mapped_source_range(map, start, end),
                );
            clusters.push(GlyphSourceCluster {
                collapsed_whitespace: false,
                right_to_left,
                bidi_level: seg.level,
                paragraph_level: seg.paragraph,
                byte_start,
                byte_end,
                utf16_start,
                utf16_end,
                pen_x: position,
                advance,
            });
        }
        let (text_start, text_end) = glyph_text_range(&mut text_ranges, &seg.text, g.cluster);
        let (gx, gy) = if seg.upright {
            upright_pen(seg, (position, seg_baseline), scale * g.x_advance as f32)
        } else {
            (
                position + scale * g.x_offset as f32,
                seg_baseline - scale * g.y_offset as f32,
            )
        };
        glyphs.push(PositionedGlyph {
            glyph_id: g.glyph_id,
            x: gx,
            y: gy,
            text_start,
            text_end,
        });
        x += advance;
        native_x += native_advance;
    }
    let (ascent, descent) = if html_font_metrics {
        let metrics = source_font_metrics(seg, html_font_scale);
        if seg.upright {
            // An upright run's box centres on the central baseline it sits on.
            central_metrics(
                metrics.ascent,
                metrics.descent,
                html_font_scale.unwrap_or(1.0),
            )
        } else {
            (metrics.ascent, metrics.descent)
        }
    } else {
        (
            seg.face.ascent_px(seg.font_size),
            seg.face.descent_px(seg.font_size),
        )
    };
    SourceRun {
        font_box: SourceFontBox {
            baseline: seg_baseline,
            ascent,
            descent,
        },
        clusters,
        run: GlyphRun {
            node_id: seg.node_id,
            glyphs,
            text: seg.text.clone(),
            face: seg.face.clone(),
            font_size: seg.font_size,
            color: seg.color,
            upright: seg.upright,
        },
    }
}

/// An upright glyph's pen in the line's frame, for a run the painter turns a quarter
/// clockwise and turns each upright glyph back about its pen: the glyph's em box starts
/// at `cell` along the line, its alphabetic baseline the font's ascent below that, and
/// it stands centred (by its horizontal `advance`) on the line's central `baseline`.
fn upright_pen(seg: &Seg, (cell, baseline): (f32, f32), advance: f32) -> (f32, f32) {
    let ascent = seg.face.html_metrics(seg.font_size).ascent;
    (cell + ascent, baseline + advance / 2.0)
}

/// The shaper's cluster starts, sorted, for each glyph's cluster byte range
/// (turbo-dom#205). The first glyph seen of a cluster takes its range; later
/// glyphs of the same cluster get an empty one.
struct ClusterTexts {
    starts: Vec<u32>,
    claimed: Vec<bool>,
}

impl ClusterTexts {
    fn new(shaped: &[crate::text::ShapedGlyph]) -> Self {
        let mut starts: Vec<u32> = shaped.iter().map(|glyph| glyph.cluster).collect();
        starts.sort_unstable();
        starts.dedup();
        let claimed = vec![false; starts.len()];
        Self { starts, claimed }
    }
}

fn glyph_text_range(clusters: &mut ClusterTexts, text: &str, cluster: u32) -> (u32, u32) {
    let index = clusters
        .starts
        .binary_search(&cluster)
        .expect("shaper cluster exists");
    if std::mem::replace(&mut clusters.claimed[index], true) {
        return (cluster, cluster);
    }
    let end = clusters
        .starts
        .get(index + 1)
        .copied()
        .unwrap_or_else(|| u32::try_from(text.len()).expect("run text fits u32"));
    (cluster, end)
}

fn same_face(a: &FontFace, b: &FontFace) -> bool {
    a.family() == b.family()
        && a.weight() == b.weight()
        && a.is_italic() == b.is_italic()
        && a.index() == b.index()
}

fn can_merge(a: &GlyphRun, b: &GlyphRun) -> bool {
    a.node_id == b.node_id
        && a.font_size == b.font_size
        && a.color == b.color
        && same_face(&a.face, &b.face)
}

fn can_merge_source(a: &SourceRun, b: &SourceRun, capture_sources: bool) -> bool {
    can_merge(&a.run, &b.run)
        && a.run.upright == b.run.upright
        && source_metadata_compatible(a, b, capture_sources)
}
fn source_metadata_compatible(a: &SourceRun, b: &SourceRun, enabled: bool) -> bool {
    if !enabled {
        return true;
    }
    a.font_box == b.font_box
        && a.run.face.data().as_ptr() == b.run.face.data().as_ptr()
        && a.run.face.index() == b.run.face.index()
}

fn merge_runs(runs: Vec<SourceRun>, capture_sources: bool) -> Vec<SourceRun> {
    let mut out: Vec<SourceRun> = Vec::new();
    for run in runs {
        match out.last_mut() {
            Some(last) if can_merge_source(last, &run, capture_sources) => {
                let base = u32::try_from(last.run.text.len()).expect("line text fits u32");
                last.run.text.push_str(&run.run.text);
                last.run
                    .glyphs
                    .extend(run.run.glyphs.into_iter().map(|mut glyph| {
                        glyph.text_start += base;
                        glyph.text_end += base;
                        glyph
                    }));
                last.clusters.extend(run.clusters);
            }
            _ => out.push(run),
        }
    }
    out
}

/// The margin-box top of an atom within its line box, per `vertical-align`: `top`
/// pins to the line top, `bottom` to the line bottom, `middle` centres, `super`/
/// `sub` shift the baseline placement off the baseline by [`valign_shift`], else
/// the margin box's bottom sits on the baseline (the CSS default). The border box
/// is then its `margin-top` below the returned margin-box top.
fn atom_margin_top(atom: &InlineAtom, height: f32, baseline: f32) -> f32 {
    let outer = atom.outer_height();
    match atom.valign {
        VAlign::Top => 0.0,
        VAlign::Bottom => height - outer,
        VAlign::Middle => (height - outer) / 2.0,
        VAlign::Super | VAlign::Sub => {
            baseline - atom.ascent() - valign_shift(atom.valign, atom.font_size)
        }
        VAlign::Baseline => baseline - atom.ascent(),
    }
}

struct LinePlacement {
    pen: f32,
    baseline: f32,
    height: f32,
    policy: (bool, bool, NativeScale),
    /// The line aligns on the central baseline (see [`NativeLineOptions::central`]).
    central: bool,
    runs: Vec<SourceRun>,
    atoms: Vec<PlacedAtom>,
    inline_edges: Vec<PlacedInlineEdge>,
    advances: Option<inline_advances::Cursor>,
    record: Option<Recorder>,
}
/// A bidi line's placed items in logical order ([`bidi::reorder_line`]) and the
/// inline boxes open at the pen.
struct Recorder {
    items: Vec<bidi::LineItem>,
    stack: Vec<NodeId>,
    /// Each open box and the item count at its start (an empty box gets a place).
    marks: Vec<(NodeId, usize)>,
    level: u8,
    /// The empty boxes placed since the last item: Chrome 156 orders an empty inline
    /// box with the item after it, so they take its level (the previous one's at the
    /// line end).
    empty: Vec<usize>,
}

impl Recorder {
    fn new(open: &[InlineEdge]) -> Self {
        Recorder {
            items: Vec::new(),
            stack: open.iter().map(|edge| edge.node_id).collect(),
            marks: Vec::new(),
            level: 0,
            empty: Vec::new(),
        }
    }
    fn push(
        &mut self,
        (x0, x1): (f32, f32),
        level: u8,
        runs: std::ops::Range<usize>,
        atom: Option<usize>,
    ) {
        self.level = level;
        for index in self.empty.drain(..) {
            self.items[index].level = level;
        }
        self.items.push(bidi::LineItem {
            x0,
            x1,
            level,
            boxes: self.stack.clone(),
            runs,
            atom,
            space: false,
        });
    }
    fn edge(&mut self, edge: &InlineEdge, x: f32) {
        if edge.start {
            self.stack.push(edge.node_id);
            self.marks.push((edge.node_id, self.items.len()));
            return;
        }
        let empty = self
            .marks
            .iter()
            .rev()
            .find(|(node, _)| *node == edge.node_id)
            .is_some_and(|(_, count)| *count == self.items.len());
        if empty {
            let level = self.level;
            self.push((x, x), level, 0..0, None);
            self.empty.push(self.items.len() - 1);
        }
        if let Some(at) = self.stack.iter().rposition(|node| *node == edge.node_id) {
            self.stack.remove(at);
        }
    }
}

impl LinePlacement {
    /// The alphabetic baseline `seg`'s glyphs sit on. On a central line the font's box
    /// centres on the line's baseline, so its alphabetic baseline lies its ascent below
    /// the box's top (Blink's sideways glyphs in vertical text).
    ///
    /// An upright run sits on the central baseline: on a line laid out on the alphabetic
    /// one (the approximate policies) it lies the same distance above it.
    fn seg_baseline(&self, seg: &Seg) -> f32 {
        if self.central == seg.upright {
            return self.baseline;
        }
        let font = source_font_metrics(seg, self.policy.2.metrics);
        let (ascent, _) = central_metrics(
            font.ascent,
            font.descent,
            self.policy.2.metrics.unwrap_or(1.0),
        );
        if seg.upright {
            self.baseline + ascent - font.ascent
        } else {
            self.baseline - ascent + font.ascent
        }
    }
    fn record_trailing_space(&mut self, x0: f32, runs: usize, space_level: Option<u8>) {
        let Some(record) = self.record.as_mut() else {
            return;
        };
        if !(self.pen > x0 || self.runs.len() > runs) {
            return;
        }
        let level = space_level.unwrap_or(record.level);
        let pending = if self.pen > x0 {
            Vec::new()
        } else {
            std::mem::take(&mut record.empty)
        };
        record.push((x0, self.pen), level, runs..self.runs.len(), None);
        if let Some(item) = record.items.last_mut() {
            item.space = true;
        }
        if !pending.is_empty() {
            record.empty = pending;
            record.empty.push(record.items.len() - 1);
        }
    }
    fn word(&mut self, word: &Word, has_next: bool) {
        let leading = self.runs.len();
        for space in &word.leading_spaces {
            let baseline = self.seg_baseline(space);
            self.runs
                .push(shape_space(space, self.pen, baseline, self.policy, 0.0));
        }
        if let Some(record) = self.record.as_mut().filter(|_| leading < self.runs.len()) {
            let level = word.segs.first().map_or(word.atom_level, |seg| seg.level);
            record.push((self.pen, self.pen), level, leading..self.runs.len(), None);
        }
        if let Some(atom) = word.atom {
            for (_, edge) in word.edges.iter().filter(|(_, edge)| edge.start) {
                self.edge(edge);
            }
            self.atom(&atom, word.atom_shift, word.atom_level);
            for (_, edge) in word.edges.iter().filter(|(_, edge)| !edge.start) {
                self.edge(edge);
            }
        } else {
            self.text(word);
        }
        let (x0, runs) = (self.pen, self.runs.len());
        self.begin_space(word, has_next);
        self.spaces(word, has_next);
        self.advance_space(word, has_next);
        self.record_trailing_space(x0, runs, word.space_level);
    }
    fn atom(&mut self, atom: &InlineAtom, shift: f32, level: u8) {
        let x0 = self.pen;
        self.atom_placed(atom, shift);
        if let Some(record) = self.record.as_mut() {
            record.push((x0, self.pen), level, 0..0, Some(self.atoms.len() - 1));
        }
    }
    fn atom_placed(&mut self, atom: &InlineAtom, shift: f32) {
        self.native_barrier(0.0);
        let margin_top = atom_margin_top(atom, self.height, self.baseline) - shift;
        self.atoms.push(PlacedAtom {
            id: atom.id,
            x: self.pen + atom.margin_left,
            y: margin_top + atom.margin_top,
        });
        let width = atom.width + atom.margin_left + atom.margin_right;
        self.pen += width;
        self.native_barrier(width);
    }
    fn begin_space(&mut self, word: &Word, has_next: bool) {
        if !has_next {
            return;
        }
        if let (Some(advances), Some((source, _))) = (&mut self.advances, word.native_space) {
            advances.begin((source, word.space_level.unwrap_or(0)));
            self.pen = advances.position();
        }
    }
    fn advance_space(&mut self, word: &Word, has_next: bool) {
        if let Some(advances) = &mut self.advances {
            if has_next {
                advances.space(word);
            }
            self.pen = advances.position();
        } else {
            self.pen += word.space_after;
        }
    }
    fn native_barrier(&mut self, advance: f32) {
        if let Some(advances) = &mut self.advances {
            advances.barrier(advance);
            self.pen = advances.position();
        }
    }
    fn edge(&mut self, edge: &InlineEdge) {
        self.native_barrier(0.0);
        if let Some(record) = self.record.as_mut() {
            record.edge(edge, self.pen);
        }
        self.inline_edges.push(PlacedInlineEdge {
            edge: edge.clone(),
            x: self.pen,
            decorated: true,
        });
        self.pen += edge.advance;
        self.native_barrier(edge.advance);
    }
    fn segment(&mut self, seg: &Seg) {
        let x0 = self.pen;
        if let Some(advances) = &mut self.advances {
            advances.begin((seg.node_id, seg.level));
            self.pen = advances.position();
        }
        let baseline = self.seg_baseline(seg);
        self.runs
            .push(shape_seg(seg, self.pen, baseline, self.policy));
        if let Some(advances) = &mut self.advances {
            advances.text((seg.node_id, seg.level), seg.native_width);
            self.pen = advances.position();
        } else {
            self.pen += seg.width;
        }
        if let Some(record) = self.record.as_mut() {
            let run = self.runs.len() - 1;
            record.push((x0, self.pen), seg.level, run..run + 1, None);
        }
    }
    fn text(&mut self, word: &Word) {
        for index in 0..=word.segs.len() {
            for (_, edge) in word.edges.iter().filter(|(at, _)| *at == index) {
                self.edge(edge);
            }
            if let Some(seg) = word.segs.get(index) {
                self.segment(seg);
            }
        }
    }
    fn spaces(&mut self, word: &Word, has_next: bool) {
        if !self.policy.1 {
            return;
        }
        let mut pen = self.pen;
        for (index, space) in word.spaces.iter().enumerate() {
            if !has_next && after_closed_box(word, space) {
                // Chrome wraps a space that opens the text after an inline box's end
                // to the next line only (miaskiewicz/turbo-dom#238).
                continue;
            }
            let advance = visible_space_advance(word, index, has_next);
            let baseline = self.seg_baseline(space);
            self.runs
                .push(shape_space(space, pen, baseline, self.policy, advance));
            if self.policy.2.advances.is_some() {
                pen += advance;
            }
        }
    }
}

/// Track `word`'s edges in `open`, the cloned boxes open before it: a cloned box's start
/// opens it, any end closes its box.
fn apply_clone_edges(open: &mut Vec<InlineEdge>, word: &Word) {
    crate::hot!("inline.clone_scan");
    for (_, edge) in &word.edges {
        if !edge.start {
            open.retain(|value| value.node_id != edge.node_id);
        } else if edge.clone_advance.is_some() {
            open.push(edge.clone());
        }
    }
}

/// End each cloned box (`open`, outermost first) on the line `last` ends: its fragment
/// there draws its end edge, which takes its own advance.
fn close_clones(last: &mut Word, open: &[InlineEdge]) {
    for edge in open.iter().rev() {
        let advance = edge.clone_advance.unwrap_or_default();
        let end = InlineEdge {
            start: false,
            advance,
            clone_advance: Some(edge.advance),
            ..edge.clone()
        };
        last.edges.push((last.segs.len(), end));
        last.width += advance;
    }
}
/// Reopen each cloned box (`open`, outermost first) at the start of the line `word`
/// begins: its fragment there draws its start edge again.
fn reopen_clones(word: &mut Word, open: &[InlineEdge]) {
    for (index, edge) in open.iter().enumerate() {
        word.edges.insert(index, (0, edge.clone()));
        word.width += edge.advance;
    }
}
/// `space` follows the word's closing inline-box edge, in a source of its own.
fn after_closed_box(word: &Word, space: &Seg) -> bool {
    let closes = word
        .edges
        .iter()
        .any(|(at, edge)| *at == word.segs.len() && !edge.start);
    closes
        && word
            .segs
            .last()
            .is_some_and(|seg| seg.node_id != space.node_id)
}
fn visible_space_advance(word: &Word, index: usize, has_next: bool) -> f32 {
    if index == 0 && has_next {
        word.native_space
            .map_or(word.space_after, |(_, advance)| advance as f32)
    } else {
        0.0
    }
}
fn shape_space(
    space: &Seg,
    pen: f32,
    baseline: f32,
    policy: (bool, bool, NativeScale),
    advance: f32,
) -> SourceRun {
    let mut run = shape_seg(space, pen, baseline, policy);
    for glyph in &mut run.clusters {
        glyph.advance = advance;
        glyph.collapsed_whitespace = true;
    }
    run
}
/// Whether a word is no in-flow content of its line: no glyphs (collapsible spaces
/// make no word), no forced break, no atom but a placeholder, and only inline edges
/// without a horizontal margin, border or padding.
fn phantom_word(word: &Word) -> bool {
    word.segs.is_empty()
        && !word.break_after
        && word.atom.is_none_or(|atom| atom.placeholder)
        && word.edges.iter().all(|(_, edge)| edge.advance == 0.0)
}

/// A line box's ascent, descent and height. A line of no text, preserved white space,
/// framed inline, in-flow atom or `<br>` is a zero-height line box (CSS 2.1 §9.4.2),
/// e.g. one holding only an absolutely positioned box's static position.
fn line_box_metrics(
    words: &[Word],
    open_edges: &[InlineEdge],
    (strut, strut_metrics): (f32, Option<NativeStrut>),
    policy: (bool, bool, NativeScale),
) -> Metrics {
    if words.iter().all(phantom_word) {
        return Metrics {
            ascent: 0.0,
            descent: 0.0,
            height: 0.0,
        };
    }
    match strut_metrics {
        Some((strut, central)) => {
            native_line_metrics(words, open_edges, strut, (policy.2.metrics, central))
        }
        None => line_metrics(words, strut, policy.1, policy.2.metrics, open_edges),
    }
}

#[allow(clippy::needless_pass_by_value)] // signature kept as relocated; borrowing instead changes nothing observable
fn place_line(
    words: Vec<Word>,
    max_width: f32,
    align: Align,
    strut: f32,
    open_edges: &[InlineEdge],
    (strut_metrics, bidi): (Option<NativeStrut>, bool),
    policy: (bool, bool, NativeScale),
) -> SourceLine {
    crate::hot!("layout.inline_line.emit");
    let m = line_box_metrics(&words, open_edges, (strut, strut_metrics), policy);
    let half_leading = (m.height - m.ascent - m.descent) / 2.0;
    let leading = policy
        .2
        .metrics
        .map_or(half_leading, |scale| (half_leading * scale).floor() / scale);
    // The approximate (non-native) policy measures fractional font metrics; Blink's
    // are whole pixels there, so its line baselines are too (#219). The native
    // policies keep their own sub-pixel baselines.
    let baseline = match (strut_metrics.map(|(metrics, _)| metrics), policy.2.metrics) {
        (Some(_), _) => m.ascent,
        (None, Some(_)) => m.ascent + leading,
        (None, None) => (m.ascent + leading).round(),
    };
    let width = measured_line_width(&words, policy.2.advances);
    let pen = align_offset(align, width, max_width);
    let mut placement = LinePlacement {
        pen,
        runs: Vec::new(),
        atoms: Vec::new(),
        inline_edges: Vec::new(),
        baseline,
        height: m.height,
        policy,
        central: strut_metrics.is_some_and(|(_, central)| central),
        advances: policy
            .2
            .advances
            .map(|scale| inline_advances::Cursor::new(scale, pen)),
        record: bidi.then(|| Recorder::new(open_edges)),
    };
    for (index, word) in words.iter().enumerate() {
        placement.word(word, index + 1 < words.len());
    }
    let LinePlacement {
        mut runs,
        mut atoms,
        mut inline_edges,
        record,
        ..
    } = placement;
    if let Some(record) = record {
        bidi::reorder_line(
            record.items,
            pen,
            open_edges,
            (&mut runs, &mut atoms, &mut inline_edges),
        );
    }
    let runs = if bidi {
        runs
    } else {
        merge_runs(runs, policy.0)
    };
    let mut output_runs = Vec::new();
    let mut clusters = Vec::new();
    let mut font_boxes = Vec::new();
    for value in runs {
        output_runs.push(value.run);
        clusters.push(value.clusters);
        font_boxes.push(value.font_box);
    }
    SourceLine {
        font_boxes,
        clusters,
        line: InlineLine {
            inline_edges,
            baseline,
            inline_origin: align_offset(align, width, max_width),
            runs: output_runs,
            atoms,
            width,
            top: 0.0,
            height: m.height,
            indent: 0.0,
        },
    }
}

fn measured_line_width(words: &[Word], scale: Option<f32>) -> f32 {
    scale.map_or_else(
        || line_used_width(words),
        |scale| inline_advances::line_width(words, scale),
    )
}

fn measured_line(words: &[Word], scale: Option<f32>) -> SourceLine {
    crate::hot!("layout.intrinsic_line.width_only");
    SourceLine {
        clusters: Vec::new(),
        font_boxes: Vec::new(),
        line: InlineLine {
            inline_edges: Vec::new(),
            baseline: 0.0,
            inline_origin: 0.0,
            runs: Vec::new(),
            atoms: Vec::new(),
            width: measured_line_width(words, scale),
            top: 0.0,
            height: 0.0,
            indent: 0.0,
        },
    }
}

fn finalize(lines: Vec<SourceLine>) -> ParagraphSourceLayout {
    let mut height = 0.0_f32;
    let mut width = 0.0_f32;
    for source in &lines {
        let line = &source.line;
        height = height.max(line.top + line.height);
        width = width.max(line.indent + line.width);
    }
    let mut output_lines = Vec::new();
    let mut clusters = Vec::new();
    let mut font_boxes = Vec::new();
    for value in lines {
        output_lines.push(value.line);
        clusters.push(value.clusters);
        font_boxes.push(value.font_boxes);
    }
    ParagraphSourceLayout {
        font_boxes,
        clusters,
        layout: ParagraphLayout {
            lines: output_lines,
            width,
            height,
        },
    }
}

/// Lay out a paragraph of inline pieces (text runs + atomic boxes, in document
/// order) into lines fitting `max_width` px. Atoms flow within the line and their
/// placements come back on each [`InlineLine::atoms`].
pub fn layout_paragraph(
    pieces: &[Piece],
    reg: &FontRegistry,
    max_width: f32,
    align: Align,
    diags: &mut Diagnostics,
) -> ParagraphLayout {
    // Width-measurement callers ignore line heights, so no strut is needed here.
    layout_paragraph_in(pieces, reg, align, diags, &|_| (0.0, max_width), 0.0)
}

/// [`layout_paragraph`] with a per-line float region — each line's `(indent,
/// width)` comes from `region` at the line's own top, so text wraps beside a
/// float and widens below it — and a block `strut` (the minimum line-box height,
/// the block's own line-height), so an empty line from `<br><br>` is one strut
/// tall. `layout_paragraph` passes a full-width region and a zero strut.
pub fn layout_paragraph_in(
    pieces: &[Piece],
    reg: &FontRegistry,
    align: Align,
    diags: &mut Diagnostics,
    region: LineRegion,
    strut: f32,
) -> ParagraphLayout {
    let words = build_pieces(
        pieces,
        reg,
        diags,
        SourcePolicy {
            capture: false,
            advances: false,
        },
        None,
    );
    finalize(wrap_and_place(
        words,
        align,
        region,
        strut,
        (false, false, NativeScale::NONE),
    ))
    .layout
}

/// The same native shaping and line-breaking result with glyph source offsets.
/// Offsets address the original input run, including collapsed whitespace; this
/// exposes real clusters rather than dividing line rectangles into guessed carets.
pub fn layout_paragraph_in_with_sources(
    pieces: &[Piece],
    reg: &FontRegistry,
    align: Align,
    diags: &mut Diagnostics,
    region: LineRegion,
    strut: f32,
) -> ParagraphSourceLayout {
    let words = build_pieces(
        pieces,
        reg,
        diags,
        SourcePolicy {
            capture: true,
            advances: false,
        },
        None,
    );
    finalize(wrap_and_place(
        words,
        align,
        region,
        strut,
        (true, false, NativeScale::NONE),
    ))
}

/// Continuous HTML text geometry with actual source clusters and rounded native
/// HTML font metrics. The original paragraph/PDF functions retain their policy.
pub fn layout_html_paragraph_in_with_sources(
    pieces: &[Piece],
    reg: &FontRegistry,
    align: Align,
    diags: &mut Diagnostics,
    region: LineRegion,
    strut: f32,
) -> ParagraphSourceLayout {
    let words = build_pieces(
        pieces,
        reg,
        diags,
        SourcePolicy {
            capture: true,
            advances: false,
        },
        None,
    );
    finalize(wrap_and_place(
        words,
        align,
        region,
        strut,
        (true, true, NativeScale::NONE),
    ))
}

#[allow(clippy::needless_pass_by_value)] // signature kept as relocated; borrowing instead changes nothing observable
pub(crate) fn layout_html_paragraph_in_with_sources_at_scale(
    pieces: &[Piece],
    reg: &FontRegistry,
    align: Align,
    diags: &mut Diagnostics,
    region: LineRegion,
    strut: f32,
    options: NativeLineOptions<'_>,
) -> ParagraphSourceLayout {
    let ParagraphWords { mut words, bidi } = build_pieces(
        pieces,
        reg,
        diags,
        SourcePolicy {
            capture: true,
            advances: options.scale.is_some(),
        },
        options.original_units,
    );
    apply_baselines(&mut words, options.baselines);
    if let Some(scale) = options.scale {
        inline_advances::prepare(&mut words, scale);
    }
    let mut placer = Placer::new(
        align,
        region,
        strut,
        (true, true, NativeScale::both(options.scale)),
    );
    placer.strut_metrics = options.strut_metrics;
    placer.central = options.central;
    placer.quirk_roots = options.quirk_roots;
    placer.bidi = bidi;
    placer.first_indent = options.first_indent;
    placer.clearance = Some(options.clearance);
    mark_last_word(&mut words);
    mark_closing_edges(&mut words);
    for word in words {
        placer.add(word);
    }
    finalize(placer.finish())
}

/// Chrome's line box model for the PDF metric policy (miaskiewicz/turbo-dom#245): the
/// lines of [`layout_paragraph_in`] (or, with `capture`, of
/// [`layout_paragraph_in_with_sources`]) aligned on a shared baseline — the block's
/// strut and every font box and atom united about it, `vertical-align` shifts from
/// `baselines`, and the quirks-mode strut — instead of stacked line heights.
pub(crate) fn layout_paragraph_in_chrome_lines(
    pieces: &[Piece],
    reg: &FontRegistry,
    (align, capture): (Align, bool),
    diags: &mut Diagnostics,
    region: LineRegion,
    strut: f32,
    lines: &NativeLineOptions<'_>,
) -> ParagraphSourceLayout {
    let ParagraphWords { mut words, bidi } = build_pieces(
        pieces,
        reg,
        diags,
        SourcePolicy {
            capture,
            advances: true,
        },
        None,
    );
    apply_baselines(&mut words, lines.baselines);
    inline_advances::prepare(&mut words, 1.0);
    let mut placer = Placer::new(align, region, strut, (capture, false, NativeScale::STATIC));
    placer.strut_metrics = lines.strut_metrics;
    placer.central = lines.central;
    placer.quirk_roots = lines.quirk_roots;
    placer.bidi = bidi;
    mark_last_word(&mut words);
    mark_closing_edges(&mut words);
    for word in words {
        placer.add(word);
    }
    finalize(placer.finish())
}

pub(crate) struct NativeLineOptions<'a> {
    pub baselines: &'a std::collections::HashMap<NodeId, f32>,
    pub strut_metrics: Option<(f32, f32)>,
    /// Quirks mode: the text and `<br>` sources directly in the block (not in an
    /// inline box), whose lines alone take the block's strut. `None` in no-quirks mode.
    pub quirk_roots: Option<&'a std::collections::HashSet<NodeId>>,
    /// The lines align on the ideographic central baseline (a vertical writing mode
    /// but `text-orientation: sideways`; Blink's `kIdeographicBaseline`,
    /// miaskiewicz/turbo-dom#239): each font's box splits its height evenly about the
    /// baseline, and an atom without a baseline of its own centres on it. The block's
    /// `strut_metrics` are already central.
    pub central: bool,
    pub scale: Option<f32>,
    pub first_indent: f32,
    pub clearance: &'a dyn Fn(f32, f32) -> f32,
    pub original_units: Option<&'a crate::layout_snapshot::text_units::NativeUnitMap>,
}

#[cfg(test)]
fn layout_runs_with_units(
    runs: &[InlineRun],
    fonts: &FontRegistry,
    width: f32,
    diags: &mut Diagnostics,
    original: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
    (html_metrics, scale): (bool, Option<f32>),
) -> ParagraphLayout {
    layout_runs_mode(
        runs,
        fonts,
        width,
        diags,
        original,
        (html_metrics, scale),
        false,
    )
}

/// Intrinsic width queries have a constant line region and consume no line height
/// or positioned glyph/source records. Keep their exact wrapping and advances.
pub(crate) fn measure_runs_with_units(
    runs: &[InlineRun],
    fonts: &FontRegistry,
    width: f32,
    diags: &mut Diagnostics,
    original: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
    policy: (bool, Option<f32>),
) -> f32 {
    layout_runs_mode(runs, fonts, width, diags, original, policy, true).width
}

/// Prepare text once for the two intrinsic widths; placement still consumes an
/// independent word stream, preserving emergency splitting and bidi mutation.
pub(crate) fn measure_intrinsic_pair(
    runs: &[InlineRun],
    fonts: &FontRegistry,
    original: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
    (html_metrics, scale): (bool, Option<f32>),
) -> (f32, f32) {
    crate::hot!("inline.intrinsic_pair_prepare");
    let pieces: Vec<_> = runs.iter().cloned().map(Piece::Run).collect();
    let scales = if html_metrics {
        NativeScale::both(scale)
    } else {
        NativeScale::STATIC
    };
    let mut words = build_pieces(
        &pieces,
        fonts,
        &mut Diagnostics::default(),
        SourcePolicy {
            capture: html_metrics,
            advances: scales.advances.is_some(),
        },
        original,
    );
    if let Some(scale) = scales.advances {
        inline_advances::prepare(&mut words.words, scale);
    }
    let measure = |words, width| {
        finalize(wrap_and_place_mode(
            words,
            Align::Left,
            &|_| (0.0, width),
            0.0,
            (html_metrics, html_metrics, scales),
            true,
        ))
        .layout
        .width
    };
    (measure(words.clone(), f32::MAX), measure(words, 0.0))
}

fn layout_runs_mode(
    runs: &[InlineRun],
    fonts: &FontRegistry,
    width: f32,
    diags: &mut Diagnostics,
    original: Option<&crate::layout_snapshot::text_units::NativeUnitMap>,
    (html_metrics, scale): (bool, Option<f32>),
    width_only: bool,
) -> ParagraphLayout {
    let pieces: Vec<_> = runs.iter().cloned().map(Piece::Run).collect();
    // A box measures with the advances its lines are placed with: the native HTML
    // path's device-scale ones (miaskiewicz/turbo-dom#241), the static path's 1/64px
    // ones at scale 1 (#246), so a shrink-to-fit width holds its own text.
    let scales = if html_metrics {
        NativeScale::both(scale)
    } else {
        NativeScale::STATIC
    };
    let mut words = build_pieces(
        &pieces,
        fonts,
        diags,
        SourcePolicy {
            capture: html_metrics,
            advances: scales.advances.is_some(),
        },
        original,
    );
    if let Some(scale) = scales.advances {
        inline_advances::prepare(&mut words.words, scale);
    }
    finalize(wrap_and_place_mode(
        words,
        Align::Left,
        &|_| (0.0, width),
        0.0,
        (html_metrics, html_metrics, scales),
        width_only,
    ))
    .layout
}

/// Lay out a paragraph of text runs only (no atoms) — a convenience for callers
/// that measure text width (e.g. flex/grid content sizing).
pub fn layout_runs(
    runs: &[InlineRun],
    reg: &FontRegistry,
    max_width: f32,
    align: Align,
    diags: &mut Diagnostics,
) -> ParagraphLayout {
    let pieces: Vec<Piece> = runs.iter().cloned().map(Piece::Run).collect();
    layout_paragraph(&pieces, reg, max_width, align, diags)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transformed_expansion_retains_original_utf16_source_cells() {
        use crate::live::testing::layout_with_fonts;
        let html = "<p id=text style='text-transform:uppercase'>aßz</p>";
        let (tree, snapshot, _) = layout_with_fonts(
            html,
            "",
            (200.0, 200.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let text = tree.children(tree.query_selector("#text").unwrap())[0];
        let source = crate::live::source_id(crate::live::testing::DOCUMENT, text);
        let cells = snapshot.text_cluster_boxes_for_source(source);
        assert!(cells
            .iter()
            .any(|cell| cell.utf16_start == 1 && cell.utf16_end == 2));
        assert!(cells
            .iter()
            .any(|cell| cell.utf16_start == 2 && cell.utf16_end == 3));
        assert!(cells.iter().all(|cell| cell.utf16_end <= 3));
        assert!(cells.iter().all(|cell| cell.rect.width.is_finite()));
    }

    #[test]
    fn wrapped_rtl_collapsed_spaces_keep_distinct_source_affinities() {
        use crate::live::testing::layout_with_fonts;
        let html = "<div id=text style='direction:rtl;width:35px;font-size:16px;line-height:20px'>abc  def</div>";
        let (tree, snapshot, _) = layout_with_fonts(
            html,
            "",
            (200.0, 200.0),
            Some(1.0),
            |_| {},
            &crate::test_support::fixture_fonts(),
        );
        let text = tree.children(tree.query_selector("#text").unwrap())[0];
        let source = crate::live::source_id(crate::live::testing::DOCUMENT, text);
        let cells = snapshot.text_cluster_boxes_for_source(source);
        let first = cells
            .iter()
            .find(|cell| cell.utf16_start == 3 && cell.collapsed_whitespace)
            .expect("first collapsed space");
        let second = cells
            .iter()
            .find(|cell| cell.utf16_start == 4 && cell.collapsed_whitespace)
            .expect("second collapsed space");
        assert!(
            second.rect.y > first.rect.y,
            "extra collapsed source belongs to the wrapped line"
        );
        assert_eq!(second.rect.width, 0.0);
        assert_eq!(second.paragraph_level, 1);
    }

    fn collection_source_run(face: FontFace) -> SourceRun {
        SourceRun {
            run: GlyphRun {
                node_id: NodeId(7),
                glyphs: vec![PositionedGlyph {
                    glyph_id: face.shape_shared("A")[0].glyph_id,
                    x: 0.0,
                    y: 0.0,
                    text_start: 0,
                    text_end: 1,
                }],
                text: "A".into(),
                face,
                font_size: 16.0,
                upright: false,
                color: Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255,
                },
            },
            clusters: Vec::new(),
            font_box: SourceFontBox {
                baseline: 12.0,
                ascent: 12.0,
                descent: 4.0,
            },
        }
    }

    #[test]
    fn shared_collection_indexes_do_not_merge_text_runs() {
        let [first, second] = FontFace::collection_fixture_faces();
        for capture_sources in [false, true] {
            let runs = vec![
                collection_source_run(first.clone()),
                collection_source_run(second.clone()),
            ];
            let merged = merge_runs(runs, capture_sources);
            assert_eq!(merged.len(), 2);
            assert_eq!(
                [merged[0].run.face.index(), merged[1].run.face.index()],
                [0, 1]
            );
            let copies = vec![
                collection_source_run(first.clone()),
                collection_source_run(first.clone()),
            ];
            let merged = merge_runs(copies, capture_sources);
            assert_eq!(merged.len(), 1);
            assert_eq!(merged[0].run.glyphs.len(), 2);
        }
    }

    fn face(reg: &FontRegistry) -> FontFace {
        reg.select(&["sans-serif"], 400, false)
            .expect("bundled sans-serif")
            .clone()
    }

    fn run(text: &str, reg: &FontRegistry, line_height: Option<f32>) -> Piece {
        Piece::Run(InlineRun {
            node_id: NodeId(0),
            text: text.to_string(),
            face: face(reg),
            families: vec!["sans-serif".to_string()],
            weight: 400,
            italic: false,
            font_size: 16.0,
            line_height,
            letter_spacing: 0.0,
            color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            valign: VAlign::Baseline,
            nowrap: false,
            preserve_spaces: false,
            forced_newlines: false,
            text_transform: crate::text::TextTransform::default(),
            word_breaking: WordBreaking::default(),
            upright: UprightText::None,
            space_advance: std::cell::Cell::new(f32::NAN),
        })
    }

    fn atom(valign: VAlign) -> InlineAtom {
        InlineAtom {
            id: 0,
            width: 10.0,
            height: 10.0,
            valign,
            font_size: 20.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            margin_left: 0.0,
            margin_right: 0.0,
            placeholder: false,
            baseline: None,
        }
    }

    fn placeholder(id: usize) -> Piece {
        Piece::Atom(InlineAtom {
            id,
            width: 0.0,
            height: 0.0,
            font_size: 0.0,
            placeholder: true,
            ..atom(VAlign::Baseline)
        })
    }

    fn edge(advance: f32, reg: &FontRegistry) -> Piece {
        Piece::Edge(InlineEdge {
            node_id: NodeId(9),
            start: true,
            advance,
            face: face(reg),
            font_size: 20.0,
            line_height: Some(20.0),
            baseline_shift: 0.0,
            contributes_metrics: true,
            valign: VAlign::Baseline,
            rtl: false,
            bidi: UnicodeBidi::Normal,
            clone_advance: None,
        })
    }

    // miaskiewicz/turbo-dom#28 item 6: a line of nothing but out-of-flow placeholders
    // (and frameless inline edges) is zero-height; a `<br>`, an in-flow atom, an edge
    // with a horizontal frame or text gives it the strut.
    #[test]
    fn placeholder_only_lines_are_zero_height() {
        let reg = FontRegistry::new();
        let height = |pieces: &[Piece]| {
            let mut diags = Diagnostics::default();
            layout_paragraph_in(
                pieces,
                &reg,
                Align::Left,
                &mut diags,
                &|_| (0.0, 500.0),
                20.0,
            )
            .height
        };
        assert_eq!(height(&[placeholder(0)]), 0.0);
        assert_eq!(height(&[placeholder(0), placeholder(1)]), 0.0);
        assert!(height(&[placeholder(0), Piece::Break]) >= 20.0);
        assert!(height(&[placeholder(0), Piece::Atom(atom(VAlign::Baseline))]) >= 20.0);
        // Edges and text need a face.
        if cfg!(feature = "bundled-fonts") {
            assert_eq!(height(&[edge(0.0, &reg), placeholder(0)]), 0.0);
            assert!(height(&[edge(1.0, &reg), placeholder(0)]) >= 20.0);
            assert!(height(&[placeholder(0), run("a", &reg, Some(20.0))]) >= 20.0);
        }
    }

    // A `<br>` splits the flow into lines; consecutive breaks leave an empty line
    // exactly one strut tall — never a fixed-height phantom block.
    #[test]
    fn forced_break_makes_strut_tall_lines() {
        let reg = FontRegistry::new();
        let mut diags = Diagnostics::default();
        let pieces = [
            run("a", &reg, Some(20.0)),
            Piece::Break,
            Piece::Break,
            run("b", &reg, Some(20.0)),
        ];
        let para = layout_paragraph_in(
            &pieces,
            &reg,
            Align::Left,
            &mut diags,
            &|_| (0.0, 500.0),
            20.0,
        );
        assert_eq!(para.lines.len(), 3, "a / empty / b");
        assert!(para.lines[1].runs.is_empty(), "middle line is empty");
        assert!(
            (para.lines[1].height - 20.0).abs() < 0.01,
            "empty line is one strut"
        );
        assert!((para.height - 60.0).abs() < 0.01, "three 20px lines");
    }

    // A trailing `<br>` ends its line but adds no phantom empty line after it.
    #[test]
    fn trailing_break_adds_no_extra_line() {
        let reg = FontRegistry::new();
        let mut diags = Diagnostics::default();
        let pieces = [run("a", &reg, Some(20.0)), Piece::Break];
        let para = layout_paragraph_in(
            &pieces,
            &reg,
            Align::Left,
            &mut diags,
            &|_| (0.0, 500.0),
            20.0,
        );
        assert_eq!(para.lines.len(), 1);
        assert!((para.height - 20.0).abs() < 0.01);
    }

    // Words wider than the region wrap onto successive lines (the `Placer` wrap arm).
    #[test]
    fn words_wrap_when_they_exceed_the_line() {
        let reg = FontRegistry::new();
        let mut diags = Diagnostics::default();
        let pieces = [run("aaaa bbbb cccc", &reg, Some(20.0))];
        let para = layout_paragraph_in(
            &pieces,
            &reg,
            Align::Left,
            &mut diags,
            &|_| (0.0, 40.0),
            20.0,
        );
        assert!(para.lines.len() >= 2, "narrow column wraps");
    }

    // `vertical-align: super`/`sub` shift an atom off the baseline by `valign_shift`;
    // the other keywords pin it to the line-box top/bottom/middle/baseline.
    #[test]
    fn atom_margin_top_honors_vertical_align() {
        let (h, base) = (30.0, 25.0);
        assert_eq!(atom_margin_top(&atom(VAlign::Top), h, base), 0.0);
        assert_eq!(atom_margin_top(&atom(VAlign::Bottom), h, base), 20.0);
        assert_eq!(atom_margin_top(&atom(VAlign::Middle), h, base), 10.0);
        assert_eq!(atom_margin_top(&atom(VAlign::Baseline), h, base), 15.0);
        // super raises (smaller margin-top), sub lowers, both by valign_shift(fs=20).
        let sup = atom_margin_top(&atom(VAlign::Super), h, base);
        let sub = atom_margin_top(&atom(VAlign::Sub), h, base);
        assert!((sup - (15.0 - 20.0 * 0.33)).abs() < 0.01);
        assert!((sub - (15.0 + 20.0 * 0.2)).abs() < 0.01);
    }

    // An atom with its own baseline (an inline-block holding text, turbo-dom#142)
    // aligns that baseline, not its bottom margin edge, and the part below it
    // grows the line's descent.
    #[test]
    fn an_atom_with_a_baseline_sits_on_it() {
        let own = InlineAtom {
            baseline: Some(7.0),
            margin_top: 2.0,
            margin_bottom: 1.0,
            ..atom(VAlign::Baseline)
        };
        assert_eq!(own.ascent(), 9.0);
        assert_eq!(atom(VAlign::Baseline).ascent(), 10.0);
        assert_eq!(atom_margin_top(&own, 30.0, 25.0), 16.0);
        let sup = atom_margin_top(
            &InlineAtom {
                valign: VAlign::Super,
                ..own
            },
            30.0,
            25.0,
        );
        assert!((sup - (16.0 - 20.0 * 0.33)).abs() < 0.01);
        let mut m = Metrics {
            ascent: 3.0,
            descent: 1.0,
            height: 0.0,
        };
        fold_atom_metrics(&own, &mut m);
        assert_eq!((m.ascent, m.descent, m.height), (9.0, 4.0, 13.0));
        let mut m = Metrics {
            ascent: 3.0,
            descent: 1.0,
            height: 0.0,
        };
        fold_native_atom(&own, 2.0, &mut m);
        assert_eq!((m.ascent, m.descent, m.height), (11.0, 2.0, 0.0));
    }

    // The super/sub baseline-shift factors (asserted against Chromium's measured
    // ~0.3383em / 0.2050em by the sub-sup conformance fixture); other aligns: 0.
    #[test]
    fn valign_shift_factors() {
        assert!((valign_shift(VAlign::Super, 100.0) - 33.0).abs() < 0.01);
        assert!((valign_shift(VAlign::Sub, 100.0) + 20.0).abs() < 0.01);
        assert_eq!(valign_shift(VAlign::Middle, 100.0), 0.0);
    }

    /// miaskiewicz/turbo-dom#166 on the live path (inline edges: a padded span): a
    /// preserved newline breaks the line, and a pre-wrap run breaks after its spaces.
    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn edged_runs_break_at_preserved_newlines_and_after_pre_wrap_spaces() {
        let lines = |body: &str| {
            let (_, snapshot, _) = crate::live::testing::layout(
                &format!("<body style='margin:0;line-height:20px'>{body}</body>"),
                "",
                (800.0, 600.0),
                Some(1.0),
            );
            let mut tops: Vec<i32> = snapshot
                .text_runs()
                .iter()
                .map(|run| snapshot.fragments()[run.fragment_index].rect.y as i32)
                .collect();
            tops.dedup();
            tops.len()
        };
        let span = |ws: &str, width: &str, text: &str| {
            format!(
                "<div style='white-space:{ws};width:{width}'>x<span style='padding:0 2px'>{text}</span></div>"
            )
        };
        assert_eq!(lines(&span("pre", "auto", "a\nb")), 2);
        assert_eq!(lines(&span("pre-line", "auto", "a \n b")), 2);
        assert_eq!(lines(&span("pre-wrap", "auto", "ab    cd")), 1);
        assert_eq!(lines(&span("pre-wrap", "1px", "ab  cd")), 2);
        assert_eq!(lines(&span("nowrap", "1px", " ab cd")), 1);
    }
    #[test]
    fn unplaced_collapsed_space_does_not_change_the_last_recorded_bidi_level() {
        let mut recorder = Recorder::new(&[]);
        recorder.push((0.0, 12.0), 2, 0..0, None);
        let mut placement = LinePlacement {
            pen: 12.0,
            baseline: 0.0,
            height: 20.0,
            policy: (false, false, NativeScale::NONE),
            central: false,
            runs: Vec::new(),
            atoms: Vec::new(),
            inline_edges: Vec::new(),
            advances: None,
            record: Some(recorder),
        };
        let mut collapsed = break_word();
        collapsed.break_after = false;
        collapsed.space_level = Some(1);
        placement.word(&collapsed, false);
        let recorder = placement.record.as_mut().unwrap();
        assert_eq!(
            recorder.items.len(),
            1,
            "a collapsed-away gap places no item"
        );
        assert_eq!(
            recorder.level, 2,
            "empty boxes must inherit the last actual item's level"
        );
        // Empty inline edges use this level when creating their zero-width item.
        recorder.push((12.0, 12.0), recorder.level, 0..0, None);
        assert_eq!(recorder.items[1].level, recorder.items[0].level);
    }

    fn allocation_runs(texts: &[&str]) -> (FontRegistry, Vec<InlineRun>) {
        let mut reg = FontRegistry::new();
        reg.add(FontFace::collection_fixture_faces()[0].clone());
        let runs = texts
            .iter()
            .map(|text| match run(text, &reg, None) {
                Piece::Run(run) => run,
                _ => unreachable!("run constructs a text piece"),
            })
            .collect();
        (reg, runs)
    }

    fn allocation_items(runs: &[InlineRun], reg: &FontRegistry) -> Vec<SourceItem> {
        flatten_chars(runs, reg, &mut Diagnostics::default(), false, None)
            .into_iter()
            .map(SourceItem::Character)
            .collect()
    }

    #[test]
    fn disabled_word_breaking_keeps_one_word_without_optional_work() {
        let (reg, runs) = allocation_runs(&["alphabet"]);
        let items = allocation_items(&runs, &reg);
        assert_eq!(auto_breaks(&items, &runs), [] as [bool; 0]);
        assert!(emergency_parts(&items, &runs, false).is_empty());
        let words = breakable_words(items, &runs, 7.0);
        assert_eq!(words.len(), 1);
        assert_eq!(
            words[0]
                .segs
                .iter()
                .map(|seg| seg.text.as_str())
                .collect::<String>(),
            "alphabet"
        );
        assert!(words[0].emergency.is_none());
        assert_eq!(words[0].space_after, 7.0);
    }

    #[test]
    fn emergency_breaks_in_a_later_run_keep_the_original_boundaries() {
        let (reg, mut runs) = allocation_runs(&["ab", "cd"]);
        runs[1].word_breaking.emergency = true;
        let items = allocation_items(&runs, &reg);
        let words = breakable_words(items, &runs, 0.0);
        assert_eq!(words.len(), 1);
        let emergency = words[0]
            .emergency
            .as_ref()
            .expect("later run enables emergency breaks");
        let texts: Vec<String> = emergency
            .iter()
            .map(|word| word.segs.iter().map(|seg| seg.text.as_str()).collect())
            .collect();
        assert_eq!(texts, ["ab", "c", "d"]);
    }

    #[cfg(feature = "hyphenation")]
    #[test]
    fn dictionary_hyphenation_only_marks_the_enabled_run() {
        let (reg, mut runs) = allocation_runs(&["hyphenation", "hyphenation"]);
        let limits = AutoHyphens::from_computed(Some("auto"), Some("en"), None).unwrap();
        runs[1].word_breaking.auto = Some(limits);
        let items = allocation_items(&runs, &reg);
        let flags = auto_breaks(&items, &runs);
        let expected = hyphenate::word_breaks(&"hyphenation".chars().collect::<Vec<_>>(), limits);
        assert_ne!(expected, [] as [usize; 0]);
        let actual: Vec<usize> = flags
            .iter()
            .enumerate()
            .filter_map(|(at, flag)| flag.then_some(at))
            .collect();
        assert_eq!(
            actual,
            expected
                .into_iter()
                .map(|at| at + "hyphenation".len())
                .collect::<Vec<_>>()
        );
        assert!(flags[.."hyphenation".len()].iter().all(|flag| !flag));
    }

    #[test]
    fn optional_work_guards_keep_soft_hyphen_and_break_all_opportunities() {
        let (reg, runs) = allocation_runs(&["ab\u{ad}cd"]);
        let words = breakable_words(allocation_items(&runs, &reg), &runs, 0.0);
        assert_eq!(words.len(), 2);
        assert!(words[0].hyphen.is_some());
        assert!(!words[0].dictionary_break);
        assert_eq!(
            words[1]
                .segs
                .iter()
                .map(|seg| seg.text.as_str())
                .collect::<String>(),
            "cd"
        );
        let (_, mut runs) = allocation_runs(&["abcd"]);
        runs[0].word_breaking.break_all = true;
        let words = breakable_words(allocation_items(&runs, &reg), &runs, 0.0);
        let text: Vec<String> = words
            .iter()
            .map(|word| word.segs.iter().map(|seg| seg.text.as_str()).collect())
            .collect();
        assert_eq!(text, ["a", "b", "c", "d"]);
    }

    #[test]
    fn segment_comparison_borrows_font_family_identity_without_copying() {
        let (reg, runs) = allocation_runs(&["ab"]);
        let items = allocation_items(&runs, &reg);
        let SourceItem::Character(first) = &items[0] else {
            unreachable!()
        };
        let SourceItem::Character(second) = &items[1] else {
            unreachable!()
        };
        assert_eq!(seg_key(first), seg_key(second));
        assert!(std::ptr::eq(
            seg_key(first).1.as_ptr(),
            first.face.family().as_ptr()
        ));
    }

    #[cfg(feature = "perf")]
    #[test]
    fn default_text_avoids_dictionary_and_emergency_processing() {
        let (reg, mut runs) = allocation_runs(&["alphabet"]);
        let items = allocation_items(&runs, &reg);
        let mut unrelated = runs[0].clone();
        unrelated.word_breaking.emergency = true;
        runs.push(unrelated);
        crate::perf::reset();
        breakable_words(items.clone(), &runs, 0.0);
        assert_eq!(crate::perf::count("layout.inline.auto_breaks"), 0);
        assert_eq!(crate::perf::count("layout.inline.emergency_split"), 0);
        runs[0].word_breaking.emergency = true;
        breakable_words(items, &runs, 0.0);
        assert_eq!(crate::perf::count("layout.inline.emergency_split"), 1);
    }
}

#[cfg(test)]
#[path = "intrinsic_width_tests.rs"]
mod intrinsic_width_tests;

#[cfg(test)]
#[path = "inline_perf_tests.rs"]
mod inline_perf_tests;
