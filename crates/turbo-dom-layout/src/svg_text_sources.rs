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
        if self.text.chars().count() > MAX_GLYPHS {
            return Err(SvgTextSourceError::Budget);
        }
        let glyphs = face.shape_in(&self.text, rtl);
        self.map_glyphs(&glyphs)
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
        let starts: Vec<_> = starts.into_iter().collect();
        let mut spans = BTreeMap::new();
        for (index, &byte) in starts.iter().enumerate() {
            let end_byte = starts.get(index + 1).copied().unwrap_or(self.text.len());
            let start = self.byte_units[&byte];
            let end = self.byte_units[&end_byte];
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

#[cfg(test)]
mod tests {
    use super::*;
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
        let glyphs = face.shape_in(source.text(), true);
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
        let units = [b'a' as u16];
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
}
