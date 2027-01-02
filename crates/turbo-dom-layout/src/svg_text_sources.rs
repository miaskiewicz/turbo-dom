//! Bounded source provenance for shaped SVG text runs.
//!
//! This module maps the shaper's UTF-8 cluster offsets back to the original DOM
//! UTF-16 text nodes. It does not claim that a run was rendered or assign glyph
//! positions; those facts must come from SVG text layout.

use std::collections::{BTreeMap, BTreeSet};

use crate::layout_snapshot::SourceId;
use crate::text::{FontFace, ShapedGlyph};

const MAX_UNITS: usize = 1_000_000;
const MAX_GLYPHS: usize = 100_000;
const MAX_SHAPING_SCALARS: usize = 8_192;
const MAX_SOURCES: usize = 100_000;
const MAX_MAPPED_RANGES: usize = 1_000_000;

/// One original text node in composed order.
#[derive(Debug, Clone, Copy)]
pub struct SvgTextSource<'a> {
    pub id: SourceId,
    pub units: &'a [u16],
}

/// A half-open UTF-16 range belonging to one original text node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvgTextSourceRange {
    pub id: SourceId,
    pub start: usize,
    pub end: usize,
}

/// A shaped glyph and the DOM ranges covered by its complete cluster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SvgTextMappedGlyph {
    pub glyph: ShapedGlyph,
    pub sources: Vec<SvgTextSourceRange>,
}

/// One positioned character in a certified simple horizontal SVG text run.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgTextSimpleCharacter {
    pub source: SvgTextSourceRange,
    pub start_x: f64,
    pub end_x: f64,
    pub baseline_y: f64,
    pub extent_y: f64,
    pub extent_height: f64,
}

/// One certified `<tspan>` nested under a simple `<text>` run (turbo-dom#667).
///
/// Start and end character indices are half-open positions into the enclosing
/// [`SvgTextSimpleGeometry::characters`]; `bbox` is the tspan's own getBBox,
/// computed from just the characters it covers at shape time.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgTextSimpleTspan {
    pub source: SourceId,
    pub start_character: usize,
    pub end_character: usize,
    pub bbox: [f64; 4],
}

/// Geometry for a simple run, before any ancestor transformation.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgTextSimpleGeometry {
    pub length: f64,
    pub bbox: [f64; 4],
    pub characters: Vec<SvgTextSimpleCharacter>,
    /// Admitted `<tspan>` children of the certified `<text>` (turbo-dom#667).
    /// Plain-text `<text>` runs leave this empty.
    pub tspans: Vec<SvgTextSimpleTspan>,
    /// The `transform` attribute of the certified `<text>`, as a 2D affine
    /// `[a b c d e f]` matrix — `None` when no `transform` attribute is set
    /// (turbo-dom#667 batch 5). Chrome 158 returns the untransformed local
    /// `getBBox` / `getStartPositionOfChar` / `getComputedTextLength`, so
    /// `length`, `bbox`, `characters` and `tspans` stay in the pre-transform
    /// local coordinate system; consumers that want screen coordinates
    /// (`getBoundingClientRect`, `getCTM`) apply this matrix.
    pub transform: Option<[f64; 6]>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SvgTextSourceError {
    #[error("SVG text exceeds the source or glyph budget")]
    Budget,
    #[error("SVG text contains unpaired UTF-16 surrogates")]
    InvalidUtf16,
    #[error("SVG text contains a duplicate source identity")]
    DuplicateSource,
    #[error("SVG text shaper returned an invalid or incomplete cluster offset")]
    InvalidCluster,
}

/// Source text and the mapping needed to relate a shaped run to its DOM nodes.
pub struct SvgTextSourceMap {
    text: String,
    byte_units: BTreeMap<usize, usize>,
    sources: Vec<(SourceId, usize, usize)>,
    units: usize,
}

impl SvgTextSourceMap {
    /// Join original UTF-16 sources without losing boundaries or surrogate pairs.
    pub fn new(sources: &[SvgTextSource<'_>]) -> Result<Self, SvgTextSourceError> {
        if sources.len() > MAX_SOURCES {
            return Err(SvgTextSourceError::Budget);
        }
        let mut seen = BTreeSet::new();
        let mut units = Vec::new();
        let mut ranges = Vec::with_capacity(sources.len());
        for source in sources {
            if !seen.insert(source.id) {
                return Err(SvgTextSourceError::DuplicateSource);
            }
            let start = units.len();
            if source.units.len() > MAX_UNITS.saturating_sub(start) {
                return Err(SvgTextSourceError::Budget);
            }
            units.extend_from_slice(source.units);
            ranges.push((source.id, start, units.len()));
        }
        let text = String::from_utf16(&units).map_err(|_| SvgTextSourceError::InvalidUtf16)?;
        let mut byte_units = BTreeMap::new();
        let mut offset = 0;
        for (byte, ch) in text.char_indices() {
            byte_units.insert(byte, offset);
            offset += ch.len_utf16();
        }
        byte_units.insert(text.len(), offset);
        Ok(Self {
            text,
            byte_units,
            sources: ranges,
            units: units.len(),
        })
    }

    /// The exact concatenated run to supply to the shaper.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Shape the exact source run and retain its original DOM provenance.
    pub fn shape(
        &self,
        face: &FontFace,
        rtl: bool,
    ) -> Result<Vec<SvgTextMappedGlyph>, SvgTextSourceError> {
        if self.text.chars().count() > MAX_SHAPING_SCALARS {
            return Err(SvgTextSourceError::Budget);
        }
        let glyphs = face.shape_in_shared(&self.text, rtl);
        self.map_glyphs(&glyphs)
    }

    /// Lay out a restricted left-to-right run using Blink's font advances.
    ///
    /// The caller must prove there are no per-character positions, rotations,
    /// length adjustments, text paths, spacing, CSS transforms or other style
    /// effects, and certify the face and host profile against its rendering
    /// engine. This returns `None` for ligatures, fallback glyphs, offsets,
    /// non-ASCII text, non-integral font sizes or coordinates outside the
    /// verified 1/64-pixel grid (fractional coordinates require size ≥ 3px).
    pub fn simple_geometry(
        &self,
        face: &FontFace,
        size: f32,
        x: f32,
        y: f32,
    ) -> Result<Option<SvgTextSimpleGeometry>, SvgTextSourceError> {
        Ok(self
            .simple_geometry_and_hit_ends(face, size, x, y)?
            .map(|(geometry, _)| geometry))
    }

    /// Compute simple geometry and unrounded glyph end positions for hit testing.
    pub fn simple_geometry_and_hit_ends(
        &self,
        face: &FontFace,
        size: f32,
        x: f32,
        y: f32,
    ) -> Result<Option<(SvgTextSimpleGeometry, Vec<f64>)>, SvgTextSourceError> {
        if !simple_geometry_input(size, x, y, &self.text) {
            return Ok(None);
        }
        if self.text.chars().any(|ch| !face.has_glyph(ch)) {
            return Ok(None);
        }
        let glyphs = self.shape(face, false)?;
        if glyphs.len() != self.text.len() {
            return Ok(None);
        }
        let metrics = face.html_metrics(size);
        if !valid_simple_metrics(metrics.ascent, metrics.descent) {
            return Ok(None);
        }
        let mut cursor = f64::from(x);
        let origin = cursor;
        let mut characters = Vec::with_capacity(glyphs.len());
        let mut hit_ends = Vec::with_capacity(glyphs.len());
        for (index, glyph) in glyphs.into_iter().enumerate() {
            if !simple_character_glyph(&glyph, index) {
                return Ok(None);
            }
            let start_x = (cursor * 64.0).floor() / 64.0;
            cursor += face.blink_glyph_advance(size, glyph.glyph.x_advance);
            let end_x = (cursor * 64.0).ceil() / 64.0;
            if ![cursor, start_x, end_x].into_iter().all(f64::is_finite) {
                return Ok(None);
            }
            hit_ends.push(cursor);
            characters.push(SvgTextSimpleCharacter {
                source: glyph.sources[0].clone(),
                start_x,
                end_x,
                baseline_y: f64::from(y),
                extent_y: f64::from(y - metrics.ascent),
                extent_height: f64::from(metrics.ascent + metrics.descent),
            });
        }
        let Some(bbox) = self.simple_bbox(face, size, x, y, &characters) else {
            return Ok(None);
        };
        Ok(Some((
            SvgTextSimpleGeometry {
                length: ((cursor - origin) * 64.0).ceil() / 64.0,
                bbox,
                characters,
                tspans: Vec::new(),
                transform: None,
            },
            hit_ends,
        )))
    }

    fn simple_bbox(
        &self,
        face: &FontFace,
        size: f32,
        x: f32,
        y: f32,
        characters: &[SvgTextSimpleCharacter],
    ) -> Option<[f64; 4]> {
        Some(if size == 0.0 && !characters.is_empty() {
            [f64::from(x), f64::from(y), 0.0, 0.0]
        } else if let (Some(first), Some(last)) = (characters.first(), characters.last()) {
            let ink = face.canvas_text_metrics(&self.text, size);
            if ![ink.ink_left, ink.ink_right, ink.ink_ascent, ink.ink_descent]
                .into_iter()
                .all(f32::is_finite)
            {
                return None;
            }
            let left = x.min(x - ink.ink_left);
            let right = (last.end_x as f32).max(x + ink.ink_right);
            let top = (first.extent_y as f32).min(y - ink.ink_ascent);
            let bottom = ((first.extent_y + first.extent_height) as f32).max(y + ink.ink_descent);
            if ![left, right, top, bottom, right - left, bottom - top]
                .into_iter()
                .all(f32::is_finite)
            {
                return None;
            }
            [
                f64::from(left),
                f64::from(top),
                f64::from(right - left),
                f64::from(bottom - top),
            ]
        } else {
            [0.0; 4]
        })
    }

    fn cluster_starts(&self, glyphs: &[ShapedGlyph]) -> Result<Vec<usize>, SvgTextSourceError> {
        let mut starts = BTreeSet::new();
        for glyph in glyphs {
            let byte = glyph.cluster as usize;
            if byte >= self.text.len() || !self.byte_units.contains_key(&byte) {
                return Err(SvgTextSourceError::InvalidCluster);
            }
            starts.insert(byte);
        }
        if starts.first().copied() != Some(0) {
            return Err(SvgTextSourceError::InvalidCluster);
        }
        Ok(starts.into_iter().collect())
    }

    fn cluster_sources(&self, start: usize, end: usize) -> Vec<SvgTextSourceRange> {
        let mut covered = Vec::new();
        let first = self
            .sources
            .partition_point(|&(_, _, source_end)| source_end <= start);
        for &(id, source_start, source_end) in &self.sources[first..] {
            if source_start >= end {
                break;
            }
            let a = start.max(source_start);
            let b = end.min(source_end);
            if a < b {
                covered.push(SvgTextSourceRange {
                    id,
                    start: a - source_start,
                    end: b - source_start,
                });
            }
        }
        covered
    }

    /// Map glyphs in their original visual order. Repeated cluster offsets share
    /// a source range; descending offsets (RTL) are accepted.
    pub fn map_glyphs(
        &self,
        glyphs: &[ShapedGlyph],
    ) -> Result<Vec<SvgTextMappedGlyph>, SvgTextSourceError> {
        if glyphs.len() > MAX_GLYPHS {
            return Err(SvgTextSourceError::Budget);
        }
        if self.units == 0 {
            return if glyphs.is_empty() {
                Ok(Vec::new())
            } else {
                Err(SvgTextSourceError::InvalidCluster)
            };
        }
        let starts = self.cluster_starts(glyphs)?;
        let mut spans = BTreeMap::new();
        for (index, &byte) in starts.iter().enumerate() {
            let end_byte = starts.get(index + 1).copied().unwrap_or(self.text.len());
            let start = self.byte_units[&byte];
            let end = self.byte_units[&end_byte];
            let covered = self.cluster_sources(start, end);
            spans.insert(byte, covered);
        }
        let mut total_ranges = 0usize;
        for glyph in glyphs {
            total_ranges = total_ranges.saturating_add(spans[&(glyph.cluster as usize)].len());
            if total_ranges > MAX_MAPPED_RANGES {
                return Err(SvgTextSourceError::Budget);
            }
        }
        Ok(glyphs
            .iter()
            .map(|glyph| SvgTextMappedGlyph {
                glyph: *glyph,
                sources: spans[&(glyph.cluster as usize)].clone(),
            })
            .collect())
    }
}

fn simple_geometry_input(size: f32, x: f32, y: f32, text: &str) -> bool {
    valid_simple_size(size, x, y)
        && valid_simple_coordinate(x)
        && valid_simple_coordinate(y)
        && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn valid_simple_size(size: f32, x: f32, y: f32) -> bool {
    size.is_finite()
        && size >= 0.0
        && size.fract() == 0.0
        && !(size < 3.0 && (x.fract() != 0.0 || y.fract() != 0.0))
        && size <= 512.0
}

fn valid_simple_coordinate(value: f32) -> bool {
    value.is_finite() && value.abs() <= 100_000.0 && (value * 64.0).fract() == 0.0
}

fn valid_simple_metrics(ascent: f32, descent: f32) -> bool {
    ascent.is_finite() && descent.is_finite() && ascent >= 0.0 && descent >= 0.0
}

fn simple_character_glyph(glyph: &SvgTextMappedGlyph, index: usize) -> bool {
    glyph.glyph.cluster as usize == index
        && glyph.glyph.x_offset == 0
        && glyph.glyph.y_offset == 0
        && glyph.glyph.x_advance >= 0
        && glyph.sources.len() == 1
        && glyph.sources[0].end - glyph.sources[0].start == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Digest;
    #[test]
    fn split_simple_geometry_guards_keep_grid_and_small_font_limits() {
        assert!(!simple_geometry_input(2.0, 0.5, 0.0, "A"));
        assert!(simple_geometry_input(3.0, 0.5, 0.0, "A"));
        assert!(simple_geometry_input(512.0, 100_000.0, -100_000.0, "AZ09"));
        assert!(!simple_geometry_input(513.0, 0.0, 0.0, "A"));
        assert!(valid_simple_coordinate(1.0 / 64.0));
        assert!(!valid_simple_coordinate(0.01));
        assert!(!simple_geometry_input(16.0, 0.0, 0.0, "é"));
    }

    fn glyph(cluster: u32) -> ShapedGlyph {
        ShapedGlyph {
            glyph_id: 1,
            x_advance: 1,
            x_offset: 0,
            y_offset: 0,
            cluster,
        }
    }
    #[test]
    fn maps_ligatures_and_rtl_without_losing_source_boundaries() {
        let a = "of".encode_utf16().collect::<Vec<_>>();
        let b = "fice".encode_utf16().collect::<Vec<_>>();
        let map = SvgTextSourceMap::new(&[
            SvgTextSource {
                id: SourceId(1),
                units: &a,
            },
            SvgTextSource {
                id: SourceId(2),
                units: &b,
            },
        ])
        .unwrap();
        let mapped = map
            .map_glyphs(&[glyph(3), glyph(1), glyph(1), glyph(0)])
            .unwrap();
        assert_eq!(
            mapped[1].sources,
            vec![
                SvgTextSourceRange {
                    id: SourceId(1),
                    start: 1,
                    end: 2
                },
                SvgTextSourceRange {
                    id: SourceId(2),
                    start: 0,
                    end: 1
                }
            ]
        );
        assert_eq!(mapped[2].sources, mapped[1].sources);
        assert_eq!(
            mapped[0].sources,
            vec![SvgTextSourceRange {
                id: SourceId(2),
                start: 1,
                end: 4
            }]
        );
    }
    #[test]
    fn maps_a_surrogate_pair_split_between_dom_nodes() {
        let map = SvgTextSourceMap::new(&[
            SvgTextSource {
                id: SourceId(1),
                units: &[0xd83d],
            },
            SvgTextSource {
                id: SourceId(2),
                units: &[0xde00, 0x61],
            },
        ])
        .unwrap();
        assert_eq!(map.text(), "😀a");
        let mapped = map.map_glyphs(&[glyph(0), glyph(4)]).unwrap();
        assert_eq!(
            mapped[0].sources,
            vec![
                SvgTextSourceRange {
                    id: SourceId(1),
                    start: 0,
                    end: 1
                },
                SvgTextSourceRange {
                    id: SourceId(2),
                    start: 0,
                    end: 1
                }
            ]
        );
        assert_eq!(
            mapped[1].sources,
            vec![SvgTextSourceRange {
                id: SourceId(2),
                start: 1,
                end: 2
            }]
        );
        assert_eq!(
            map.map_glyphs(&[glyph(1)]),
            Err(SvgTextSourceError::InvalidCluster)
        );
    }
    #[test]
    fn simple_geometry_matches_pinned_chrome_web_font() {
        let font = include_bytes!("../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
        let face = FontFace::from_web_font_bytes(font.to_vec(), "Probe", 400, false).unwrap();
        let units = "ABC".encode_utf16().collect::<Vec<_>>();
        let source = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(9),
            units: &units,
        }])
        .unwrap();
        let actual = source
            .simple_geometry(&face, 20.0, 10.0, 30.0)
            .unwrap()
            .unwrap();
        assert_eq!(actual.length, 41.125);
        let (_, hit_ends) = source
            .simple_geometry_and_hit_ends(&face, 20.0, 10.0, 30.0)
            .unwrap()
            .unwrap();
        for (character, hit_end) in actual.characters.iter().zip(&hit_ends) {
            assert!(*hit_end >= character.start_x && *hit_end <= character.end_x);
        }
        assert!(actual
            .characters
            .iter()
            .zip(&hit_ends)
            .any(|(character, hit_end)| *hit_end != character.end_x));
        assert_eq!(
            actual
                .characters
                .iter()
                .map(|c| (c.start_x, c.end_x, c.extent_y, c.extent_height))
                .collect::<Vec<_>>(),
            vec![
                (10.0, 24.453_125, 12.0, 22.0),
                (24.4375, 37.796_875, 12.0, 22.0),
                (37.78125, 51.125, 12.0, 22.0)
            ]
        );
    }

    #[test]
    fn simple_geometry_matches_more_pinned_chrome_cases() {
        let font = include_bytes!("../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
        let face = FontFace::from_web_font_bytes(font.to_vec(), "Probe", 400, false).unwrap();
        for (size, text, width) in [
            (10.0, "A", 7.234_375),
            (16.0, "ABC", 32.90625),
            (20.0, "AV", 26.3125),
            (23.0, "iii", 19.171_875),
        ] {
            let units = text.encode_utf16().collect::<Vec<_>>();
            let source = SvgTextSourceMap::new(&[SvgTextSource {
                id: SourceId(9),
                units: &units,
            }])
            .unwrap();
            let actual = source
                .simple_geometry(&face, size, 10.0, 30.0)
                .unwrap()
                .unwrap();
            assert_eq!(actual.length, width, "{size} {text}");
        }
    }

    #[test]
    fn simple_geometry_matches_pinned_chrome_boundary_cases() {
        let font = include_bytes!("../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
        let face = FontFace::from_web_font_bytes(font.to_vec(), "Probe", 400, false).unwrap();
        let units = "ABC".encode_utf16().collect::<Vec<_>>();
        let source = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(9),
            units: &units,
        }])
        .unwrap();
        for (size, x, y, width, ascent, height) in [
            (1.0, -100_000.0, -100_000.0, 2.0625, 1.0, 1.0),
            (512.0, 100_000.0, 100_000.0, 1052.75, 456.0, 567.0),
            (256.0, 0.0, 0.0, 526.375, 228.0, 283.0),
        ] {
            let actual = source.simple_geometry(&face, size, x, y).unwrap().unwrap();
            assert_eq!(actual.length, width);
            assert_eq!(actual.characters[0].extent_y, f64::from(y - ascent));
            assert_eq!(actual.characters[0].extent_height, height);
        }
    }

    #[test]
    fn simple_geometry_matches_chrome_across_verified_scales() {
        let font = include_bytes!("../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
        let face = FontFace::from_web_font_bytes(font.to_vec(), "Probe", 400, false).unwrap();
        let control: serde_json::Value = serde_json::from_str(include_str!(
            "../tests/fixtures/svg-text-simple-scales-chrome158.json"
        ))
        .unwrap();
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            format!("{:x}", sha2::Sha256::digest(font)),
            control["fontSha256"]
        );
        assert_eq!(control["deviceScales"], serde_json::json!([1, 2]));
        for row in control["result"].as_array().unwrap() {
            let size = row[0].as_f64().unwrap() as f32;
            let text = row[1].as_str().unwrap();
            let units = text.encode_utf16().collect::<Vec<_>>();
            let source = SvgTextSourceMap::new(&[SvgTextSource {
                id: SourceId(9),
                units: &units,
            }])
            .unwrap();
            let run = source
                .simple_geometry(&face, size, 10.0, 30.0)
                .unwrap()
                .unwrap();
            assert_eq!(run.length, row[2].as_f64().unwrap(), "{size} {text}");
            for (character, expected) in run.characters.iter().zip(row[3].as_array().unwrap()) {
                let got = [
                    character.start_x,
                    character.end_x,
                    character.extent_y,
                    character.end_x - character.start_x,
                    character.extent_height,
                ];
                for (value, want) in got.into_iter().zip(expected.as_array().unwrap()) {
                    assert_eq!(value, want.as_f64().unwrap(), "{size} {text}");
                }
            }
        }
    }

    #[test]
    fn simple_geometry_bbox_includes_glyph_ink() {
        let font = include_bytes!("../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
        let face = FontFace::from_web_font_bytes(font.to_vec(), "Probe", 400, false).unwrap();
        let units = "j".encode_utf16().collect::<Vec<_>>();
        let source = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(9),
            units: &units,
        }])
        .unwrap();
        let run = source
            .simple_geometry(&face, 20.0, 10.0, 30.0)
            .unwrap()
            .unwrap();
        assert_eq!(run.bbox, [9.423_828_125, 12.0, 6.138_671_875, 22.257_812_5]);
    }

    #[test]
    fn simple_geometry_zero_size_keeps_addressable_characters() {
        let font = include_bytes!("../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
        let face = FontFace::from_web_font_bytes(font.to_vec(), "Probe", 400, false).unwrap();
        let units = "ABC".encode_utf16().collect::<Vec<_>>();
        let source = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(9),
            units: &units,
        }])
        .unwrap();
        let run = source
            .simple_geometry(&face, 0.0, 10.0, 30.0)
            .unwrap()
            .unwrap();
        assert_eq!(run.characters.len(), 3);
        assert_eq!(run.length, 0.0);
        assert_eq!(run.bbox, [10.0, 30.0, 0.0, 0.0]);
    }

    #[test]
    fn simple_geometry_declines_unverified_inputs() {
        let font = include_bytes!("../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf");
        let face = FontFace::from_web_font_bytes(font.to_vec(), "Probe", 400, false).unwrap();
        let units = "A😀".encode_utf16().collect::<Vec<_>>();
        let source = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(9),
            units: &units,
        }])
        .unwrap();
        assert_eq!(
            source.simple_geometry(&face, 20.0, 10.0, 30.0).unwrap(),
            None
        );
        let units = "ABC".encode_utf16().collect::<Vec<_>>();
        let source = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(9),
            units: &units,
        }])
        .unwrap();
        assert_eq!(
            source.simple_geometry(&face, 20.5, 10.0, 30.0).unwrap(),
            None
        );
        assert_eq!(
            source.simple_geometry(&face, 20.0, 10.001, 30.0).unwrap(),
            None
        );
        assert_eq!(
            source.simple_geometry(&face, 20.0, 10.0, 30.001).unwrap(),
            None
        );
        assert_eq!(
            source.simple_geometry(&face, 2.0, 10.5, 30.0).unwrap(),
            None
        );
        let fractional = source
            .simple_geometry(&face, 20.0, 10.5, 30.25)
            .unwrap()
            .unwrap();
        assert_eq!(fractional.characters[0].start_x, 10.5);
        assert_eq!(fractional.characters[0].baseline_y, 30.25);
        assert_eq!(
            source.simple_geometry(&face, 513.0, 10.0, 30.0).unwrap(),
            None
        );
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn maps_real_shaped_run_to_original_utf16() {
        let registry = crate::FontRegistry::new();
        let face = registry
            .select(&["sans-serif"], 400, false)
            .expect("bundled face");
        let units = "office".encode_utf16().collect::<Vec<_>>();
        let source = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(9),
            units: &units,
        }])
        .unwrap();
        let mapped = source.shape(face, false).unwrap();
        let covered: BTreeSet<_> = mapped
            .iter()
            .flat_map(|glyph| glyph.sources.iter().flat_map(|span| span.start..span.end))
            .collect();
        assert_eq!(covered, (0..units.len()).collect());
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn maps_real_rtl_shaper_output_without_reordering_it() {
        let registry = crate::FontRegistry::new();
        let face = registry
            .select(&["sans-serif"], 400, false)
            .expect("bundled face");
        let units = "אבג".encode_utf16().collect::<Vec<_>>();
        let source = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(10),
            units: &units,
        }])
        .unwrap();
        let glyphs = face.shape_in_shared(source.text(), true);
        let mapped = source.shape(face, true).unwrap();
        assert_eq!(
            mapped.iter().map(|g| g.glyph.cluster).collect::<Vec<_>>(),
            glyphs.iter().map(|g| g.cluster).collect::<Vec<_>>()
        );
        let covered: BTreeSet<_> = mapped
            .iter()
            .flat_map(|glyph| glyph.sources.iter().flat_map(|span| span.start..span.end))
            .collect();
        assert_eq!(covered, (0..units.len()).collect());
    }

    #[test]
    fn bounds_repeated_cluster_source_expansion() {
        let units = [u16::from(b'a')];
        let sources = (0..2000)
            .map(|id| SvgTextSource {
                id: SourceId(id),
                units: &units,
            })
            .collect::<Vec<_>>();
        let map = SvgTextSourceMap::new(&sources).unwrap();
        let glyphs = vec![glyph(0); 1000];
        assert_eq!(map.map_glyphs(&glyphs), Err(SvgTextSourceError::Budget));
    }

    #[test]
    fn rejects_invalid_and_unmapped_inputs() {
        assert!(matches!(
            SvgTextSourceMap::new(&[SvgTextSource {
                id: SourceId(1),
                units: &[0xd800]
            }]),
            Err(SvgTextSourceError::InvalidUtf16)
        ));
        assert!(matches!(
            SvgTextSourceMap::new(&[
                SvgTextSource {
                    id: SourceId(1),
                    units: &[]
                },
                SvgTextSource {
                    id: SourceId(1),
                    units: &[]
                }
            ]),
            Err(SvgTextSourceError::DuplicateSource)
        ));
        let map = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(1),
            units: &[65, 66],
        }])
        .unwrap();
        assert_eq!(map.map_glyphs(&[]), Err(SvgTextSourceError::InvalidCluster));
        assert_eq!(
            map.map_glyphs(&[glyph(1)]),
            Err(SvgTextSourceError::InvalidCluster)
        );
    }

    fn coverage_face() -> FontFace {
        FontFace::from_web_font_bytes(
            include_bytes!("../assets/fonts/inter/Inter-Regular.otf").to_vec(),
            "Inter",
            400,
            false,
        )
        .unwrap()
    }

    #[test]
    fn original_source_count_and_joined_unit_budgets_fail_before_shaping() {
        let empty = (0..=MAX_SOURCES)
            .map(|id| SvgTextSource {
                id: SourceId(id as u64),
                units: &[],
            })
            .collect::<Vec<_>>();
        assert!(matches!(
            SvgTextSourceMap::new(&empty),
            Err(SvgTextSourceError::Budget)
        ));
        let units = vec![u16::from(b'a'); MAX_UNITS];
        assert!(matches!(
            SvgTextSourceMap::new(&[
                SvgTextSource {
                    id: SourceId(1),
                    units: &units
                },
                SvgTextSource {
                    id: SourceId(2),
                    units: &[65]
                },
            ]),
            Err(SvgTextSourceError::Budget)
        ));
    }

    #[test]
    fn source_shaping_and_supplied_glyph_work_have_separate_caps() {
        let units = vec![u16::from(b'a'); MAX_SHAPING_SCALARS + 1];
        let map = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(1),
            units: &units,
        }])
        .unwrap();
        assert_eq!(
            map.shape(&coverage_face(), false),
            Err(SvgTextSourceError::Budget)
        );
        let glyphs = vec![glyph(0); MAX_GLYPHS + 1];
        assert_eq!(map.map_glyphs(&glyphs), Err(SvgTextSourceError::Budget));
    }

    #[test]
    fn empty_original_sources_have_empty_geometry_and_no_addressable_glyph() {
        let map = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(1),
            units: &[],
        }])
        .unwrap();
        assert_eq!(map.map_glyphs(&[]), Ok(Vec::new()));
        assert_eq!(
            map.map_glyphs(&[glyph(0)]),
            Err(SvgTextSourceError::InvalidCluster)
        );
        let (geometry, ends) = map
            .simple_geometry_and_hit_ends(&coverage_face(), 16.0, 10.0, 20.0)
            .unwrap()
            .unwrap();
        assert_eq!(geometry.length, 0.0);
        assert_eq!(geometry.bbox, [0.0; 4]);
        assert!(geometry.characters.is_empty() && ends.is_empty());
    }

    #[test]
    fn simple_geometry_declines_real_font_fallback_and_ligatures() {
        let units = [u16::from(b'A')];
        let map = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(1),
            units: &units,
        }])
        .unwrap();
        let fixture = crate::test_support::ic_fixture_face();
        assert!(!fixture.has_glyph('A'));
        assert_eq!(map.simple_geometry(&fixture, 16.0, 0.0, 0.0), Ok(None));
        let face = FontFace::from_web_font_bytes(
            include_bytes!("../assets/fonts/pt-serif/PTSerif-Regular.ttf").to_vec(),
            "PT Serif",
            400,
            false,
        )
        .unwrap();
        let units = "fi".encode_utf16().collect::<Vec<_>>();
        let map = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(2),
            units: &units,
        }])
        .unwrap();
        assert!(map.shape(&face, false).unwrap().len() < units.len());
        assert_eq!(map.simple_geometry(&face, 16.0, 0.0, 0.0), Ok(None));
    }

    #[test]
    fn simple_geometry_declines_real_font_with_negative_ascender() {
        let map = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(1),
            units: &[u16::from(b'a')],
        }])
        .unwrap();
        let face = FontFace::from_bytes(
            include_bytes!("../assets/fonts/ic-fixture/UnusableMetrics.ttf").to_vec(),
            "Unusable Metrics",
            400,
            false,
        )
        .unwrap();
        assert!(face.has_glyph('a'));
        assert_eq!(map.shape(&face, false).unwrap().len(), 1);
        assert!(face.html_metrics(16.0).ascent < 0.0);
        assert_eq!(map.simple_geometry(&face, 16.0, 0.0, 0.0), Ok(None));
        assert!(map
            .simple_geometry(&crate::test_support::ic_fixture_face(), 16.0, 0.0, 0.0)
            .unwrap()
            .is_some());
    }

    #[test]
    fn simple_geometry_declines_real_equal_count_multi_character_clusters() {
        let map = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(1),
            units: &[u16::from(b'a'), u16::from(b'b')],
        }])
        .unwrap();
        let face = FontFace::from_bytes(
            include_bytes!("../assets/fonts/ic-fixture/AsciiCluster.ttf").to_vec(),
            "ASCII Cluster",
            400,
            false,
        )
        .unwrap();
        let glyphs = map.shape(&face, false).unwrap();
        assert_eq!(glyphs.len(), 2);
        assert_eq!(
            glyphs
                .iter()
                .map(|glyph| glyph.glyph.glyph_id)
                .collect::<Vec<_>>(),
            [2, 3]
        );
        assert!(glyphs.iter().all(|glyph| glyph.glyph.cluster == 0));
        assert_eq!(glyphs[0].sources[0].end - glyphs[0].sources[0].start, 2);
        assert_eq!(map.simple_geometry(&face, 16.0, 0.0, 0.0), Ok(None));
    }

    #[test]
    fn svg_admission_rejects_nonfinite_negative_and_off_grid_inputs() {
        let map = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(1),
            units: &[65],
        }])
        .unwrap();
        let face = coverage_face();
        for (size, x, y) in [
            (f32::NAN, 0.0, 0.0),
            (-1.0, 0.0, 0.0),
            (16.0, f32::INFINITY, 0.0),
            (16.0, 100_001.0, 0.0),
            (16.0, 0.0, f32::NEG_INFINITY),
            (16.0, 0.0, -100_001.0),
            (2.0, 0.0, 0.5),
        ] {
            assert_eq!(map.simple_geometry(&face, size, x, y), Ok(None));
        }
        assert!(valid_simple_size(2.0, 0.0, 0.0));
        assert!(!valid_simple_coordinate(f32::NAN));
        assert!(!valid_simple_coordinate(100_001.0));
    }

    #[test]
    fn svg_metric_admission_rejects_each_invalid_axis() {
        assert!(valid_simple_metrics(12.0, 4.0));
        for (ascent, descent) in [
            (f32::NAN, 4.0),
            (12.0, f32::INFINITY),
            (-1.0, 4.0),
            (12.0, -1.0),
        ] {
            assert!(!valid_simple_metrics(ascent, descent));
        }
    }

    #[test]
    fn svg_character_admission_rejects_each_provenance_and_position_fault() {
        let valid = SvgTextMappedGlyph {
            glyph: glyph(0),
            sources: vec![SvgTextSourceRange {
                id: SourceId(7),
                start: 0,
                end: 1,
            }],
        };
        assert!(simple_character_glyph(&valid, 0));
        let mut faults = vec![valid.clone(); 6];
        faults[0].glyph.x_offset = 1;
        faults[1].glyph.y_offset = 1;
        faults[2].glyph.x_advance = -1;
        faults[3].sources.clear();
        faults[4].sources.push(valid.sources[0].clone());
        faults[5].sources[0].end = 2;
        for fault in faults {
            assert!(!simple_character_glyph(&fault, 0));
        }
        assert!(!simple_character_glyph(&valid, 1));
    }

    #[test]
    fn empty_source_boundaries_are_not_reported_as_glyph_ranges() {
        let map = SvgTextSourceMap::new(&[
            SvgTextSource {
                id: SourceId(1),
                units: &[65],
            },
            SvgTextSource {
                id: SourceId(2),
                units: &[],
            },
            SvgTextSource {
                id: SourceId(3),
                units: &[66],
            },
        ])
        .unwrap();
        let mapped = map.map_glyphs(&[glyph(0)]).unwrap();
        assert_eq!(
            mapped[0]
                .sources
                .iter()
                .map(|range| range.id)
                .collect::<Vec<_>>(),
            [SourceId(1), SourceId(3)]
        );
        assert_eq!(
            map.map_glyphs(&[glyph(2)]),
            Err(SvgTextSourceError::InvalidCluster)
        );
    }

    #[test]
    fn zero_sized_empty_source_has_no_synthetic_bbox() {
        let map = SvgTextSourceMap::new(&[]).unwrap();
        let geometry = map
            .simple_geometry(&coverage_face(), 0.0, 10.0, 20.0)
            .unwrap()
            .unwrap();
        assert_eq!(geometry.bbox, [0.0; 4]);
        assert!(geometry.characters.is_empty());
    }

    #[test]
    fn bbox_defensive_checks_reject_nonfinite_ink_and_extent_overflow() {
        let map = SvgTextSourceMap::new(&[SvgTextSource {
            id: SourceId(1),
            units: &[65],
        }])
        .unwrap();
        let face = coverage_face();
        let mut characters = map
            .simple_geometry(&face, 16.0, 0.0, 0.0)
            .unwrap()
            .unwrap()
            .characters;
        assert!(map
            .simple_bbox(&face, f32::INFINITY, 0.0, 0.0, &characters)
            .is_none());
        characters[0].extent_y = -f64::from(f32::MAX);
        characters[0].extent_height = f64::from(f32::MAX) * 2.0;
        assert!(map
            .simple_bbox(&face, 16.0, 0.0, 0.0, &characters)
            .is_none());
    }

    #[test]
    fn fixed_point_glyph_advances_bound_the_public_cursor_domain() {
        let face = coverage_face();
        for size in [0.0, 512.0, f32::MAX] {
            for advance in [i32::MIN, 0, i32::MAX] {
                let pixels = face.blink_glyph_advance(size, advance);
                assert!(pixels.is_finite());
                assert!((-32_768.0..32_768.0).contains(&pixels));
            }
        }
        let cursor_bound = 100_000.0 + (MAX_SHAPING_SCALARS as f64) * 32_768.0;
        assert!((cursor_bound * 64.0).is_finite());
        assert!(cursor_bound < 2.0_f64.powi(29));
    }
}
