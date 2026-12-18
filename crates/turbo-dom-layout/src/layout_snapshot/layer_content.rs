//! Owned text and native paint-style content joined to one layer capture.
use super::{LayerCaptureIdentity, LayerStackSnapshot, LayoutSnapshot};
use crate::{Fragment, FragmentContent};
use std::collections::{BTreeMap, BTreeSet};

const MAX_UNITS: usize = 65_536;
const MAX_GLYPHS: usize = 65_536;

/// One actual positioned native glyph. Shaped ranges index UTF-8 bytes in
/// `shaped_text`; optional source ranges index original source UTF-16 units.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerNativeGlyph {
    pub glyph_id: u16,
    pub position: [f32; 2],
    pub shaped_byte_range: [u32; 2],
    pub source_utf16_range: Option<[usize; 2]>,
    pub collapsed_whitespace: Option<bool>,
    pub source_advance: Option<f32>,
    pub bidi_level: Option<u8>,
}

/// Actual native paint input, after shaping and text transformation. This is
/// per fragment, not DOM innerText, logical reading order or visibility proof.
/// Font size and color are native paint values, not a complete computed style.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerNativeText {
    pub shaped_text: String,
    /// Per-fragment glyph-cluster text in native glyph order. Only available
    /// with source provenance; zero-advance CSS-collapsed whitespace is omitted.
    /// This does not impose DOM reading order or establish pixel visibility.
    pub glyph_text: Option<String>,
    pub glyphs: Vec<LayerNativeGlyph>,
    pub font_size: f32,
    pub color_rgba8: [u8; 4],
    pub vertical: bool,
    pub upright: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerPaintContentKind {
    Text(LayerNativeText),
    /// A native box's solid background only; gradients/borders/effects are not
    /// described here. `None` means no solid background, not no box paint.
    BoxBackground(Option<[u8; 4]>),
    Other,
    BudgetExceeded,
    InvalidTextGeometry,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerFragmentContent {
    pub fragment_id: usize,
    /// A proven native `::marker` owner. Anonymous fragments do not acquire a
    /// guessed source ID or `::before/::after` attribution.
    pub marker_owner_source_id: Option<u64>,
    pub content: LayerPaintContentKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LayerSourceTextContent {
    /// Original source UTF-16 when supplied to native capture; otherwise the
    /// native source input encoded as UTF-16. See `original_utf16_preserved`.
    Text {
        units: Vec<u16>,
        original_utf16_preserved: bool,
    },
    BudgetExceeded,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerSourceText {
    pub source_id: u64,
    pub content: LayerSourceTextContent,
}

/// One owned coherent native layer/content capture. All fragment IDs join
/// `layers.items`; source IDs are caller-owned native identities. No guest code
/// runs. Identity labels do not establish host freshness. The text table covers
/// captured text participants only, not hidden/unlaid-out DOM content.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LayerPaintContent {
    pub layers: LayerStackSnapshot,
    pub fragments: Vec<LayerFragmentContent>,
    pub source_texts: Vec<LayerSourceText>,
    pub text_units_retained: usize,
    pub glyphs_retained: usize,
}

fn native_fragments<'a>(fragment: &'a Fragment, out: &mut Vec<&'a Fragment>) {
    out.push(fragment);
    for i in fragment.paint_order() {
        native_fragments(&fragment.children[i], out);
    }
}

fn text_budget_exceeded(
    units: usize,
    glyphs: usize,
    remaining_units: usize,
    remaining_glyphs: usize,
) -> bool {
    units > remaining_units || glyphs > remaining_glyphs
}

impl LayoutSnapshot {
    /// Capture layers and their actual native text/style inputs together.
    /// At most 10,000 paint items, 65,536 combined source/shaped/glyph-text UTF-16 units,
    /// and 65,536 glyphs are retained. Text fragments are atomic: a fragment
    /// that exceeds either remaining budget is explicitly omitted, never cut
    /// through a glyph cluster. Source strings are deduplicated and charged to
    /// the same unit budget. Existing layer truncation flags remain authoritative.
    ///
    /// Glyph/source provenance is present only when the underlying snapshot
    /// captured it; shaped paint text remains available for box-only snapshots.
    #[must_use]
    pub fn capture_layer_paint_content(
        &self,
        identity: LayerCaptureIdentity,
        max_items: usize,
        max_units: usize,
        max_glyphs: usize,
    ) -> LayerPaintContent {
        let layers = self.capture_layer_stack(identity, max_items);
        let mut native = Vec::new();
        // Match the native producer's own work bound before traversing.
        if !layers.work_budget_exceeded {
            native_fragments(self.galley(), &mut native);
        }
        let runs: BTreeMap<_, _> = self
            .text_runs()
            .iter()
            .map(|run| (run.fragment_index, run))
            .collect();
        let sources: BTreeMap<_, _> = self
            .text_sources()
            .iter()
            .map(|source| (source.source_id, source))
            .collect();
        let mut remaining_units = max_units.min(MAX_UNITS);
        let mut remaining_glyphs = max_glyphs.min(MAX_GLYPHS);
        let initial_units = remaining_units;
        let initial_glyphs = remaining_glyphs;
        let mut fragments = Vec::with_capacity(layers.items.len());
        let mut requested = BTreeSet::new();
        for item in &layers.items {
            let fragment = native[item.fragment_id];
            let content = match &fragment.content {
                FragmentContent::TextLine {
                    glyphs,
                    text,
                    font_size,
                    color,
                    vertical,
                    upright,
                    ..
                } => {
                    if let Some(id) = item.source_id {
                        requested.insert(super::SourceId(id));
                    }
                    let units = text.encode_utf16().count();
                    if text_budget_exceeded(units, glyphs.len(), remaining_units, remaining_glyphs)
                    {
                        LayerPaintContentKind::BudgetExceeded
                    } else if !font_size.is_finite()
                        || glyphs.iter().any(|g| {
                            !g.x.is_finite()
                                || !g.y.is_finite()
                                || text
                                    .get(g.text_start as usize..g.text_end as usize)
                                    .is_none()
                        })
                    {
                        LayerPaintContentKind::InvalidTextGeometry
                    } else {
                        let run = runs
                            .get(&item.fragment_id)
                            .filter(|run| run.glyphs.len() == glyphs.len());
                        let glyph_text = run.map(|run| {
                            glyphs
                                .iter()
                                .zip(&run.glyphs)
                                .filter(|(_, source)| {
                                    !(source.source.collapsed_whitespace
                                        && source.source.advance == 0.0)
                                })
                                .map(|(glyph, _)| glyph.text(text))
                                .collect::<String>()
                        });
                        let units = units
                            + glyph_text
                                .as_ref()
                                .map_or(0, |text| text.encode_utf16().count());
                        if units > remaining_units {
                            LayerPaintContentKind::BudgetExceeded
                        } else {
                            remaining_units -= units;
                            remaining_glyphs -= glyphs.len();
                            LayerPaintContentKind::Text(LayerNativeText {
                                shaped_text: text.clone(),
                                glyph_text,
                                font_size: *font_size,
                                color_rgba8: [color.r, color.g, color.b, color.a],
                                vertical: *vertical,
                                upright: *upright,
                                glyphs: glyphs
                                    .iter()
                                    .enumerate()
                                    .map(|(i, g)| {
                                        let source = run.map(|run| &run.glyphs[i].source);
                                        LayerNativeGlyph {
                                            glyph_id: g.glyph_id,
                                            position: [g.x, g.y],
                                            shaped_byte_range: [g.text_start, g.text_end],
                                            source_utf16_range: source
                                                .map(|s| [s.utf16_start, s.utf16_end]),
                                            collapsed_whitespace: source
                                                .map(|s| s.collapsed_whitespace),
                                            bidi_level: source.map(|s| s.bidi_level),
                                            source_advance: source.map(|s| s.advance),
                                        }
                                    })
                                    .collect(),
                            })
                        }
                    }
                }
                FragmentContent::Box { background, .. } => {
                    LayerPaintContentKind::BoxBackground(background.map(|c| [c.r, c.g, c.b, c.a]))
                }
                _ => LayerPaintContentKind::Other,
            };
            fragments.push(LayerFragmentContent {
                fragment_id: item.fragment_id,
                marker_owner_source_id: self.list_marker_owner(item.fragment_id).map(|id| id.0),
                content,
            });
        }
        let source_texts = requested
            .into_iter()
            .map(|id| {
                let original = self.text_original_units(id);
                let content = if let Some(source) = sources.get(&id) {
                    let size =
                        original.map_or_else(|| source.text.encode_utf16().count(), <[u16]>::len);
                    if size > remaining_units {
                        LayerSourceTextContent::BudgetExceeded
                    } else {
                        remaining_units -= size;
                        LayerSourceTextContent::Text {
                            units: original.map_or_else(
                                || source.text.encode_utf16().collect(),
                                <[u16]>::to_vec,
                            ),
                            original_utf16_preserved: original.is_some(),
                        }
                    }
                } else {
                    LayerSourceTextContent::Unavailable
                };
                LayerSourceText {
                    source_id: id.0,
                    content,
                }
            })
            .collect();
        LayerPaintContent {
            layers,
            fragments,
            source_texts,
            text_units_retained: initial_units - remaining_units,
            glyphs_retained: initial_glyphs - remaining_glyphs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::testing;
    fn identity() -> LayerCaptureIdentity {
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 3,
            revision: 4,
        }
    }
    #[test]
    fn overflowing_caller_font_size_cannot_publish_native_glyph_content() {
        use crate::layout_snapshot::{snapshot_styled_tree, SnapshotInputs};
        use crate::{
            ComputedStyle, Diagnostics, FontRegistry, ImageCtx, NoImages, StyledElement,
            StyledNode, Tag,
        };
        let mut fonts = FontRegistry::new();
        fonts.add(crate::test_support::go());
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let styled = [StyledNode::Element(StyledElement {
            tag: Tag::Html("div".into()),
            source: None,
            attrs: vec![],
            style: ComputedStyle::from_pairs([
                ("display", "block"),
                ("font-family", "Go"),
                ("font-size", "1e100px"),
            ]),
            children: vec![StyledNode::Text("hello".to_owned().into())],
        })];
        let snapshot = snapshot_styled_tree(
            &styled,
            &[],
            &SnapshotInputs {
                width: 300.0,
                height: 300.0,
                fonts: &fonts,
                images: &images,
            },
            &mut Diagnostics::default(),
        )
        .unwrap();
        let content = snapshot.capture_layer_paint_content(identity(), 10_000, 65_536, 65_536);
        assert!(content
            .fragments
            .iter()
            .any(|fragment| fragment.content == LayerPaintContentKind::InvalidTextGeometry));
        assert!(!content
            .fragments
            .iter()
            .any(|fragment| matches!(fragment.content, LayerPaintContentKind::Text(_))));
        assert_eq!(content.glyphs_retained, 0);
    }

    #[test]
    fn joined_glyph_text_is_charged_before_retaining_a_run() {
        let (_, snapshot, _) = testing::layout_with_fixture_fonts(
            "<!doctype html><body style='margin:0'>hello</body>",
            "",
            (300.0, 300.0),
            Some(1.0),
        );
        let content = snapshot.capture_layer_paint_content(identity(), 10_000, 9, 65_536);
        assert!(content
            .fragments
            .iter()
            .any(|fragment| fragment.content == LayerPaintContentKind::BudgetExceeded));
        assert!(!content
            .fragments
            .iter()
            .any(|fragment| matches!(fragment.content, LayerPaintContentKind::Text(_))));
        assert_eq!(content.glyphs_retained, 0);
        let exact = snapshot.capture_layer_paint_content(identity(), 10_000, 10, 65_536);
        assert!(exact.fragments.iter().any(
            |fragment| matches!(&fragment.content, LayerPaintContentKind::Text(text)
                if text.shaped_text == "hello" && text.glyph_text.as_deref() == Some("hello"))
        ));
        assert_eq!(exact.text_units_retained, 10);
    }

    #[test]
    fn column_rule_content_stays_opaque() {
        let (_, snapshot, _) = testing::layout_with_fixture_fonts(
            "<body><div style='column-count:2;column-gap:20px;column-rule-style:solid;column-rule-width:2px;column-rule-color:red;width:100px;height:40px'><div>one</div><div>two</div></div></body>",
            "", (300.0, 300.0), Some(1.0),
        );
        let content = snapshot.capture_layer_paint_content(identity(), 10_000, 65_536, 65_536);
        assert!(content
            .fragments
            .iter()
            .any(|fragment| fragment.content == LayerPaintContentKind::Other));
    }

    #[test]
    fn joins_transformed_native_text_sources_styles_and_marker_owners() {
        let html="<!doctype html><body style='margin:0'><div id=t style='font-size:20px;color:rgb(17,34,51);text-transform:uppercase'>a  b</div><ol><li id=i>item</li></ol><div style='display:none'>gone</div>";
        let (tree, snapshot, _) =
            testing::layout_with_fixture_fonts(html, "", (300.0, 300.0), Some(1.0));
        let result = snapshot.capture_layer_paint_content(identity(), 10_000, 65_536, 65_536);
        assert_eq!(result.layers.items.len(), result.fragments.len());
        let text = result
            .fragments
            .iter()
            .filter_map(|f| match &f.content {
                LayerPaintContentKind::Text(t) => Some(t),
                _ => None,
            })
            .collect::<Vec<_>>();
        let transformed: Vec<_> = text
            .iter()
            .filter(|t| t.color_rgba8 == [17, 34, 51, 255])
            .collect();
        let shaped: String = transformed.iter().map(|t| t.shaped_text.as_str()).collect();
        assert_eq!(shaped, "A  B", "{transformed:?}");
        let glyph_text: String = transformed
            .iter()
            .map(|t| t.glyph_text.as_deref().unwrap())
            .collect();
        assert_eq!(glyph_text, "A B");
        assert!(transformed
            .iter()
            .flat_map(|t| &t.glyphs)
            .any(|g| g.collapsed_whitespace == Some(true) && g.source_advance == Some(0.0)));
        assert!(transformed.iter().all(|t| t.font_size == 20.0));
        assert!(transformed
            .iter()
            .flat_map(|t| &t.glyphs)
            .all(|g| g.source_utf16_range.is_some()));
        assert!(text.iter().all(|t| !t.shaped_text.contains("gone")));
        assert!(result.source_texts.iter().any(|s|matches!(&s.content,LayerSourceTextContent::Text{units,..} if String::from_utf16_lossy(units)=="a  b")));
        let owner = testing::id(&tree, "#i").0;
        assert!(result
            .fragments
            .iter()
            .any(|f| f.marker_owner_source_id == Some(owner)));
        for content in &result.fragments {
            assert!(result
                .layers
                .items
                .iter()
                .any(|i| i.fragment_id == content.fragment_id));
        }
        #[cfg(feature = "serde")]
        {
            let json = serde_json::to_value(&result).unwrap();
            assert_eq!(json["layers"]["identity"]["revision"], 4);
        }
    }
    #[test]
    fn shaped_text_and_native_styles_match_pinned_chrome_control() {
        use sha2::{Digest, Sha256};
        let control: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/layer-content-chrome158.json"
        ))
        .unwrap();
        assert_eq!(control["browser"], "158.0.8127.88");
        assert_eq!(
            control["executableSha256"],
            "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
        );
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                Sha256::digest(include_bytes!(
                    "../../../../scripts/layer-content-chrome-control.mjs"
                ))
            )
        );
        let (_, snapshot, _) = testing::layout_with_fixture_fonts(
            control["html"].as_str().unwrap(),
            "",
            (300.0, 300.0),
            Some(1.0),
        );
        let result = snapshot.capture_layer_paint_content(identity(), 10_000, 65_536, 65_536);
        let text: Vec<_> = result
            .fragments
            .iter()
            .filter_map(|f| match &f.content {
                LayerPaintContentKind::Text(t) if t.color_rgba8 == [17, 34, 51, 255] => Some(t),
                _ => None,
            })
            .collect();
        // This fixture is one simple LTR line. Keep each fragment unchanged.
        let shaped: String = text
            .iter()
            .map(|t| t.glyph_text.as_deref().unwrap())
            .collect();
        assert_eq!(
            shaped,
            control["result"]["rendered"].as_str().unwrap(),
            "{text:?}"
        );
        assert!(!text.is_empty());
        for run in text {
            assert_eq!(
                format!("{}px", run.font_size),
                control["result"]["fontSize"]
            );
            assert_eq!(
                format!(
                    "rgb({}, {}, {})",
                    run.color_rgba8[0], run.color_rgba8[1], run.color_rgba8[2]
                ),
                control["result"]["color"]
            );
        }
        assert!(result.source_texts.iter().any(|s|matches!(&s.content,LayerSourceTextContent::Text{units,..} if String::from_utf16_lossy(units)==control["result"]["raw"].as_str().unwrap())));
        assert!(!control["result"]["bodyRendered"]
            .as_str()
            .unwrap()
            .contains("gone"));
        assert!(!result.fragments.iter().any(|f|matches!(&f.content,LayerPaintContentKind::Text(t) if t.shaped_text.contains("gone"))));
    }
    #[test]
    fn bounds_are_atomic_and_retained_content_outlives_snapshot() {
        let (_, snapshot, _) = testing::layout_with_fixture_fonts(
            "<!doctype html><body><div>hello world</div></body>",
            "",
            (300.0, 300.0),
            Some(1.0),
        );
        let zero = snapshot.capture_layer_paint_content(identity(), 10_000, 0, 0);
        assert_eq!(zero.text_units_retained, 0);
        assert_eq!(zero.glyphs_retained, 0);
        assert!(zero
            .fragments
            .iter()
            .any(|f| f.content == LayerPaintContentKind::BudgetExceeded));
        assert!(zero
            .source_texts
            .iter()
            .all(|s| s.content == LayerSourceTextContent::BudgetExceeded));
        let tiny = snapshot.capture_layer_paint_content(identity(), 10_000, 3, 1);
        assert!(tiny.text_units_retained <= 3 && tiny.glyphs_retained <= 1);
        let empty = snapshot.capture_layer_paint_content(identity(), 0, 65_536, 65_536);
        assert!(empty.fragments.is_empty() && empty.source_texts.is_empty());
        assert!(empty.layers.items_truncated);
        let retained = snapshot.capture_layer_paint_content(identity(), 10_000, 65_536, 65_536);
        drop(snapshot);
        assert!(retained.fragments.iter().any(|f|matches!(&f.content,LayerPaintContentKind::Text(t) if t.shaped_text.contains("hello"))));
    }
    #[test]
    fn box_only_capture_does_not_invent_source_clusters() {
        let (_, snapshot, _) = testing::layout_with_fixture_fonts(
            "<!doctype html><body>plain</body>",
            "",
            (300.0, 300.0),
            None,
        );
        let content = snapshot.capture_layer_paint_content(identity(), 10_000, 65_536, 65_536);
        let text = content
            .fragments
            .iter()
            .find_map(|f| match &f.content {
                LayerPaintContentKind::Text(t) => Some(t),
                _ => None,
            })
            .unwrap();
        assert_eq!(text.shaped_text, "plain");
        assert!(text.glyph_text.is_none());
        assert!(text.glyphs.iter().all(|g| g.source_utf16_range.is_none()));
    }
}
