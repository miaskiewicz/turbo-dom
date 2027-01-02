use std::collections::HashMap;
use std::fmt::Write as _;

use sha2::{Digest, Sha256};

use turbo_dom::{Handle, Tree};

use super::testing::{capture_light, light_children, DOCUMENT};
use super::*;
use crate::layout_snapshot::GeometryKind;
use crate::style::parse_declarations;
use crate::{FontRegistry, ImageCtx, NoImages, StyledElement};

fn live<'a>(tree: &'a Tree, provider: &'a dyn Fn(Handle) -> &'a [Handle]) -> LiveTree<'a> {
    LiveTree {
        tree,
        document: DOCUMENT,
        children: provider,
    }
}

fn captured(tree: &Tree) -> Result<LiveCapture, LiveError> {
    let children = light_children(tree);
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    capture(&live(tree, &provider))
}

fn path(capture: &LiveCapture, node: Handle) -> Vec<usize> {
    capture
        .identities
        .iter()
        .find(|identity| identity.id == source_id(DOCUMENT, node))
        .unwrap()
        .path
        .clone()
}

fn body(tree: &Tree) -> Handle {
    tree.query_selector("body").unwrap()
}

#[test]
fn source_ids_carry_the_document_and_the_handle() {
    let tree = Tree::parse("<p></p>");
    let p = tree.query_selector("p").unwrap();
    let id = source_id(7, p);
    assert_eq!(source_document(id), 7);
    assert_eq!(source_handle(id), p);
    assert_ne!(source_id(8, p), id);
    let empty = LiveCapture::empty(3, 9);
    assert_eq!((empty.document, empty.tree_version), (3, 9));
    assert!(empty.identities.is_empty() && empty.body.is_none() && !empty.quirks);
}

#[test]
fn paths_count_kept_composed_children_and_skip_comments_doctypes_and_pis() {
    let mut tree = Tree::parse("<!doctype html><body><i id=a></i><!--c--><b id=b>t</b></body>");
    let body = body(&tree);
    let pi = tree.create_processing_instruction("x", "y");
    tree.insert_before(body, pi, tree.children(body).first().copied());
    let (a, b) = (
        tree.get_element_by_id("a").unwrap(),
        tree.get_element_by_id("b").unwrap(),
    );
    let capture = captured(&tree).unwrap();
    assert_eq!(path(&capture, a), [0, 1, 0]);
    assert_eq!(path(&capture, b), [0, 1, 1]);
    let text = tree.children(b)[0];
    assert_eq!(path(&capture, text), [0, 1, 1, 0]);
    // Children are recorded before their parents.
    let order: Vec<_> = capture
        .identities
        .iter()
        .map(|identity| identity.id)
        .collect();
    let at = |node| order.iter().position(|&id| id == source_id(DOCUMENT, node));
    assert!(at(text) < at(b) && at(b) < at(body));
    assert_eq!(
        capture.original_text[&source_id(DOCUMENT, text)],
        "t".encode_utf16().collect::<Vec<_>>()
    );
    assert_eq!(capture.body, Some(source_id(DOCUMENT, body)));
    assert!(!capture.quirks);
    assert_eq!(capture.tree_version, tree.version);
}

#[test]
fn a_composed_provider_reorders_and_hides_children() {
    let tree = Tree::parse("<body><i id=a></i><b id=b></b><u id=c></u></body>");
    let body = body(&tree);
    let [a, b, c] = ["a", "b", "c"].map(|id| tree.get_element_by_id(id).unwrap());
    let mut children = light_children(&tree);
    children.insert(body, vec![c, a]);
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let capture = capture(&live(&tree, &provider)).unwrap();
    assert_eq!(path(&capture, c), [0, 1, 0]);
    assert_eq!(path(&capture, a), [0, 1, 1]);
    assert!(capture
        .identities
        .iter()
        .all(|identity| identity.id != source_id(DOCUMENT, b)));
}

#[test]
fn quirks_documents_and_framesets_report_their_body() {
    let tree = Tree::parse("<p>x</p>");
    let capture = captured(&tree).unwrap();
    assert!(capture.quirks);
    assert_eq!(capture.body, Some(source_id(DOCUMENT, body(&tree))));
    let frames = Tree::parse("<!doctype html><frameset></frameset>");
    assert_eq!(captured(&frames).unwrap().body, None);
}

#[test]
fn only_the_outermost_svg_is_a_viewport_and_other_namespaces_are_rejected() {
    let tree = Tree::parse("<svg id=o><svg id=i></svg></svg><p><svg id=s></svg></p>");
    let capture = captured(&tree).unwrap();
    let ids = ["o", "s"].map(|id| source_id(DOCUMENT, tree.get_element_by_id(id).unwrap()));
    assert_eq!(capture.svg_viewports, ids);
    let mut tree = Tree::parse("");
    let body = body(&tree);
    let other = tree.create_element_namespace(None, "x");
    tree.append_child(body, other);
    assert_eq!(captured(&tree).unwrap_err(), LiveError::Namespace);
}

// miaskiewicz/turbo-dom#376: a composed MathML subtree no longer fails the capture; its
// outermost element is tracked as a MathML root so the style pass can give it placeholder
// box metrics (inline-block, 0×0), and nested `<math>` subtrees never nest their roots.
#[test]
fn only_the_outermost_math_is_a_mathml_root() {
    let tree = Tree::parse(
        "<math id=o><mrow><mi>x</mi><math id=i></math></mrow></math><p><math id=s></math></p>",
    );
    let capture = captured(&tree).unwrap();
    let ids = ["o", "s"].map(|id| source_id(DOCUMENT, tree.get_element_by_id(id).unwrap()));
    assert_eq!(capture.math_roots, ids);
}

// miaskiewicz/turbo-dom#376: the placeholder MathML style. The root is a 0x0
// inline-block and every MathML element under it takes `display: none`, so no MathML
// content (here a `<mrow>` with an `<mi>`'s text) gets a box until MathML layout lands.
#[test]
fn mathml_descendants_take_display_none_under_a_zero_sized_root() {
    let (tree, snapshot, styles) = super::testing::layout(
        "<body style='margin:0'><math id=m><mrow id=r><mi id=x>x</mi></mrow></math></body>",
        "",
        (800.0, 600.0),
        Some(1.0),
    );
    let m = tree.get_element_by_id("m").unwrap();
    assert_eq!(
        styles[&source_id(DOCUMENT, m)].style.get("display"),
        Some("inline-block")
    );
    assert_eq!(border(&snapshot, m), (0.0, 0.0));
    for id in ["r", "x"] {
        let node = tree.get_element_by_id(id).unwrap();
        let source = source_id(DOCUMENT, node);
        assert_eq!(styles[&source].style.get("display"), Some("none"), "{id}");
        assert!(
            snapshot
                .source(source)
                .is_none_or(|placed| placed.fragment_indices.is_empty()),
            "{id} is laid out"
        );
    }
}

#[test]
fn budgets_follow_the_counting_rules() {
    // Nodes: counted before filtering (3 elements + comments).
    let mut tree = Tree::parse("");
    let body = body(&tree);
    for _ in 0..MAX_NODES - 3 {
        let comment = tree.create_comment("");
        tree.append_child(body, comment);
    }
    assert_eq!(captured(&tree).unwrap().identities.len(), 3);
    let comment = tree.create_comment("");
    tree.append_child(body, comment);
    assert_eq!(captured(&tree).unwrap_err(), LiveError::NodeBudget);
    // Depth: elements up to MAX_DEPTH (html 1, body 2).
    let mut tree = Tree::parse("");
    let mut parent = self::body(&tree);
    for _ in 0..MAX_DEPTH - 2 {
        let div = tree.create_element("div");
        tree.append_child(parent, div);
        parent = div;
    }
    let text = tree.create_text_node("x");
    tree.append_child(parent, text);
    captured(&tree).unwrap();
    let deeper = tree.create_element("i");
    tree.append_child(parent, deeper);
    assert_eq!(captured(&tree).unwrap_err(), LiveError::DepthBudget);
    // Text: the lossy UTF-8 length (a lone surrogate is 3 bytes).
    let mut tree = Tree::parse("");
    let body = self::body(&tree);
    let lone = tree.create_text_node_utf16(&vec![0xDC00; MAX_TEXT_BYTES / 3]);
    tree.append_child(body, lone);
    let rest = tree.create_text_node(&"x".repeat(MAX_TEXT_BYTES % 3));
    tree.append_child(body, rest);
    captured(&tree).unwrap();
    tree.append_data(rest, "x");
    assert_eq!(captured(&tree).unwrap_err(), LiveError::TextBudget);
    // Attributes: qualified names plus values.
    let mut tree = Tree::parse("<svg><use></use></svg>");
    let use_element = tree.query_selector("use").unwrap();
    let value = "a".repeat(MAX_ATTRIBUTE_BYTES - "xlink:href".len());
    tree.set_attribute_ns(
        use_element,
        Some("http://www.w3.org/1999/xlink"),
        "xlink:href",
        &value,
    );
    captured(&tree).unwrap();
    tree.set_attribute(use_element, "x", "");
    assert_eq!(captured(&tree).unwrap_err(), LiveError::AttributeBudget);
    let mut left = 0;
    assert_eq!(
        capture::charge(&mut left, usize::MAX, 1),
        Err(LiveError::AttributeOverflow)
    );
}

#[test]
fn the_first_violation_in_composed_order_wins() {
    let mut tree = Tree::parse("");
    let body = body(&tree);
    let foreign = tree.create_element_namespace(None, "x");
    tree.set_attribute(foreign, "title", &"a".repeat(MAX_ATTRIBUTE_BYTES));
    tree.append_child(body, foreign);
    let text = tree.create_text_node(&"x".repeat(MAX_TEXT_BYTES + 1));
    tree.append_child(body, text);
    assert_eq!(captured(&tree).unwrap_err(), LiveError::Namespace);
    tree.remove_child(body, foreign);
    tree.append_child(body, foreign);
    assert_eq!(captured(&tree).unwrap_err(), LiveError::TextBudget);
}

struct Styled {
    tree: Tree,
    children: HashMap<Handle, Vec<Handle>>,
}

impl Styled {
    fn new(html: &str) -> Self {
        let tree = Tree::parse(html);
        let children = light_children(&tree);
        Styled { tree, children }
    }

    fn el(&self, id: &str) -> Handle {
        self.tree.get_element_by_id(id).unwrap()
    }

    fn run<T>(
        &self,
        origins: &[OriginRules],
        overrides: &[(Handle, &str)],
        depth: &dyn Fn(Handle) -> Result<u32, String>,
        hook: impl FnOnce(&mut [StyledNode]) -> Result<T, String>,
    ) -> Result<(LayoutSnapshot, T), LiveError> {
        self.run_contexts(origins, overrides, depth, &[], hook)
    }

    fn run_contexts<T>(
        &self,
        origins: &[OriginRules],
        overrides: &[(Handle, &str)],
        depth: &dyn Fn(Handle) -> Result<u32, String>,
        contexts: &[SourceId],
        hook: impl FnOnce(&mut [StyledNode]) -> Result<T, String>,
    ) -> Result<(LayoutSnapshot, T), LiveError> {
        let provider = |h: Handle| self.children.get(&h).map_or(&[][..], Vec::as_slice);
        let capture = capture_light(&self.tree, &self.children);
        let overrides: HashMap<_, _> = overrides.iter().copied().collect();
        let inline_override = |h: Handle| overrides.get(&h).copied();
        let inline_declarations = |text: &str| {
            if text.contains("FAIL") {
                Err("inline parse failed".to_string())
            } else {
                Ok(parse_declarations(text))
            }
        };
        let style = LiveStyle {
            tree: live(&self.tree, &provider),
            origins,
            scope_depth: depth,
            inline_override: &inline_override,
            inline_declarations: &inline_declarations,
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        snapshot_with_stacking_contexts(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            contexts,
            hook,
            &SnapshotInputs {
                width: 200.0,
                height: 100.0,
                fonts: &fonts,
                images: &images,
            },
            &mut Diagnostics::default(),
        )
    }
}

fn rule(declarations: &str, targets: &[Handle], specificity: (u32, u32, u32)) -> PreMatched {
    PreMatched {
        depth: 0,
        declarations: parse_declarations(declarations),
        targets: targets
            .iter()
            .map(|&h| MatchedTarget {
                source: source_id(DOCUMENT, h),
                specificity,
            })
            .collect(),
    }
}

fn border(snapshot: &LayoutSnapshot, node: Handle) -> (f32, f32) {
    let source = snapshot.source(source_id(DOCUMENT, node)).unwrap();
    let fragment = source
        .fragment_indices
        .iter()
        .map(|&i| &snapshot.fragments()[i])
        .find(|f| f.kind == GeometryKind::BorderBox)
        .unwrap();
    (fragment.rect.width, fragment.rect.height)
}

#[test]
fn variable_budget_fails_before_post_cascade_can_erase_evidence() {
    let doc = Styled::new("<div id='subject'></div>");
    let subject = doc.el("subject");
    let mut css = String::from("--x0:1px;");
    for n in 1..24 {
        write!(css, "--x{n}:var(--x{}) var(--x{});", n - 1, n - 1).unwrap();
    }
    css.push_str("inline-size:var(--x23)");
    let rules = [rule(&css, &[subject], (0, 0, 1))];
    let origins = [OriginRules {
        origin: CascadeOrigin::Author,
        rules: rules.iter().map(Some).collect(),
    }];
    let called = std::cell::Cell::new(false);
    let result = doc.run(&origins, &[], &|_| Ok(0), |_| {
        called.set(true);
        Ok(())
    });
    assert!(!called.get());
    assert!(matches!(
        result,
        Err(LiveError::Snapshot(SvgSnapshotError::Text(
            crate::layout_snapshot::TextSnapshotError::Snapshot(
                crate::layout_snapshot::SnapshotError::VariableComputation
            )
        )))
    ));
}

#[test]
fn uncertified_actual_parent_preserves_legacy_absolute_scroll_and_hit() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let doc = Styled::new(
        "<body><div id=p><div id=spacer></div><div id=owner><div id=a></div></div></div></body>",
    );
    let [parent, spacer, owner, child] = ["p", "spacer", "owner", "a"].map(|id| doc.el(id));
    let rules = [
        rule(
            "position:absolute;left:40px;top:30px;width:100px;height:100px",
            &[parent],
            (0, 0, 1),
        ),
        rule("height:20px", &[spacer], (0, 0, 1)),
        rule(
            "display:block;width:100px;height:80px;overflow:hidden;will-change:transform",
            &[owner],
            (0, 0, 1),
        ),
        rule(
            "position:absolute;left:5px;top:7px;width:20px;height:10px",
            &[child],
            (0, 0, 1),
        ),
    ];
    let origins = [OriginRules {
        origin: CascadeOrigin::Author,
        rules: rules.iter().map(Some).collect(),
    }];
    let (snapshot, styles) = doc
        .run(&origins, &[], &|_| Ok(0), |styled| {
            fn rebuild_parent(nodes: &mut [StyledNode], parent: Handle) {
                for node in nodes {
                    let StyledNode::Element(element) = node else {
                        continue;
                    };
                    if element.source == Some(parent) {
                        element.style = crate::ComputedStyle::from_pairs(element.style.iter());
                    }
                    rebuild_parent(&mut element.children, parent);
                }
            }
            rebuild_parent(styled, parent);
            Ok(super::testing::collect(styled))
        })
        .unwrap();
    let id = |handle| source_id(DOCUMENT, handle);
    let rect = metrics::element_geometry(&snapshot, id(child))
        .unwrap()
        .bounds;
    assert_eq!(
        [rect.x, rect.y, rect.width, rect.height],
        [45.0, 37.0, 20.0, 10.0]
    );
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id(owner), [0.0, 10.0])]);
    assert_eq!(
        scroll::scroll_translation(&snapshot, &styles, id(child), &offsets).unwrap(),
        [0.0, 20.0]
    );
    assert_eq!(
        hit::elements_at_point(&snapshot, &styles, &offsets, [50.0, 20.0])
            .unwrap()
            .first(),
        Some(&id(child))
    );
}

#[test]
fn explicit_context_evidence_survives_post_cascade_reconstruction_without_css_markers() {
    let doc = Styled::new(
        "<body>before<div id='subject'>inside<div id='inner'></div></div><div id='cover'></div>after",
    );
    let [subject, inner, cover] = ["subject", "inner", "cover"].map(|id| doc.el(id));
    let rules = [
        rule(
            "position:relative;width:100px;height:100px",
            &[subject],
            (0, 0, 1),
        ),
        rule("position:absolute;inset:0;z-index:100", &[inner], (0, 0, 1)),
        rule(
            "position:absolute;left:0;top:0;width:100px;height:100px;z-index:1",
            &[cover],
            (0, 0, 1),
        ),
    ];
    let origins = [OriginRules {
        origin: CascadeOrigin::Author,
        rules: rules.iter().map(Some).collect(),
    }];
    for contexts in [vec![], vec![source_id(DOCUMENT, subject)]] {
        let (snapshot, styles) = doc
            .run_contexts(&origins, &[], &|_| Ok(0), &contexts, |styled| {
                fn rebuild(nodes: &mut [StyledNode]) {
                    for node in nodes {
                        let StyledNode::Element(element) = node else {
                            continue;
                        };
                        element.style = crate::ComputedStyle::from_pairs(element.style.iter());
                        rebuild(&mut element.children);
                    }
                }
                rebuild(styled);
                Ok(super::testing::collect(styled))
            })
            .unwrap();
        let mut text: Vec<_> = snapshot
            .text_sources()
            .iter()
            .map(|source| source.text.as_str())
            .collect();
        text.sort_unstable();
        assert_eq!(text, ["after", "before", "inside"]);
        let hits = crate::cssom_view::hit::elements_at_point(
            &snapshot,
            &styles,
            &std::collections::BTreeMap::new(),
            [50.0, 50.0],
        )
        .unwrap();
        let expected = if contexts.is_empty() { inner } else { cover };
        assert_eq!(hits.first(), Some(&source_id(DOCUMENT, expected)));
    }
}

#[test]
fn explicit_context_source_rejects_foreign_absent_and_text_identities() {
    let doc = Styled::new("<body><div id='subject'>text</div>");
    let subject = doc.el("subject");
    let text = doc.tree.children(subject)[0];
    for source in [
        source_id(DOCUMENT + 1, subject),
        source_id(DOCUMENT, text),
        source_id(DOCUMENT, Handle::from_raw(u32::MAX)),
    ] {
        assert_eq!(
            doc.run_contexts(&[], &[], &|_| Ok(0), &[source], |_| Ok(()))
                .err(),
            Some(invalid_context())
        );
    }
}

#[test]
fn explicit_context_source_rejects_stale_or_other_document_capture() {
    let doc = Styled::new("<body><div id='subject'></div>");
    let provider = |h| doc.children.get(&h).map_or(&[][..], Vec::as_slice);
    let mut captured = capture_light(&doc.tree, &doc.children);
    let contexts = [source_id(DOCUMENT, doc.el("subject"))];
    let mut style = LiveStyle {
        tree: live(&doc.tree, &provider),
        origins: &[],
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    captured.tree_version += 1;
    assert_eq!(
        validated_contexts(&style, &captured, &contexts).unwrap_err(),
        invalid_context()
    );
    captured.tree_version = doc.tree.version;
    style.tree.document += 1;
    assert_eq!(
        validated_contexts(&style, &captured, &contexts).unwrap_err(),
        invalid_context()
    );
}

fn find(nodes: &[StyledNode], node: Handle) -> Option<&StyledElement> {
    nodes.iter().find_map(|styled| {
        let element = styled.as_element()?;
        if element.source == Some(node) {
            Some(element)
        } else {
            find(&element.children, node)
        }
    })
}

#[test]
#[allow(clippy::similar_names)] // `snapshot` / `styles` name the two results of one call
fn pre_matched_rules_rank_by_origin_specificity_and_order_under_inline_and_hints() {
    let styled = Styled::new(
        "<body style='margin:0'><div id=a width=20 style='height:5px'></div><div id=b bgcolor=red width=30></div></body>",
    );
    let (a, b) = (styled.el("a"), styled.el("b"));
    // Chrome's `html.css` `div { display: block }` (miaskiewicz/turbo-dom#375): this
    // test builds its own origins instead of using `LIVE_UA`, so the block rule joins
    // the UA origin here.
    let ua = [
        rule("width:90px;height:90px", &[a, b], (0, 0, 1)),
        rule("display:block", &[a, b], (0, 0, 1)),
    ];
    let author = [
        rule("width:40px", &[a], (0, 1, 0)),
        rule("width:50px", &[a], (0, 0, 1)),
        rule("height:7px", &[b], (0, 0, 0)),
    ];
    let origins = [
        OriginRules {
            origin: CascadeOrigin::UserAgent,
            rules: ua.iter().map(Some).collect(),
        },
        OriginRules {
            origin: CascadeOrigin::Author,
            rules: author.iter().map(Some).collect(),
        },
    ];
    let (snapshot, styles) = styled
        .run(&origins, &[], &|_| Ok(0), |nodes| {
            Ok([a, b].map(|node| find(nodes, node).unwrap().style.clone()))
        })
        .unwrap();
    // The more specific author rule beats the later one; the inline height wins.
    assert_eq!(border(&snapshot, a), (40.0, 5.0));
    // Presentational hints sit under author rules but over the UA.
    assert_eq!(border(&snapshot, b), (30.0, 7.0));
    assert_eq!(styles[1].get("background-color"), Some("red"));
}

#[test]
fn the_inline_override_replaces_an_existing_style_attribute_only() {
    let mut styled = Styled::new(
        "<body style='margin:0'><div id=a style='width:10px;height:5px' title=t></div><div id=b></div></body>",
    );
    let (a, b) = (styled.el("a"), styled.el("b"));
    styled
        .tree
        .set_attribute_ns(a, Some("http://www.w3.org/1999/xlink"), "xlink:title", "x");
    styled.children = light_children(&styled.tree);
    let overrides = [(a, "width:30px;height:5px"), (b, "width:40px;height:5px")];
    // Chrome's `html.css` `div { display: block }` (miaskiewicz/turbo-dom#375): this
    // test builds its own origins instead of using `LIVE_UA`, so the block rule joins
    // the UA origin here (CSSOM-style inline overrides sit above the UA).
    let ua = [rule("display:block", &[a, b], (0, 0, 1))];
    let origins = [OriginRules {
        origin: CascadeOrigin::UserAgent,
        rules: ua.iter().map(Some).collect(),
    }];
    let (snapshot, attrs) = styled
        .run(&origins, &overrides, &|_| Ok(0), |nodes| {
            Ok(find(nodes, a).unwrap().attrs.clone())
        })
        .unwrap();
    assert_eq!(border(&snapshot, a), (30.0, 5.0));
    assert_eq!(border(&snapshot, b), (200.0, 0.0));
    let attrs: Vec<_> = attrs
        .iter()
        .map(|attr| (attr.name.as_str(), attr.value.as_str()))
        .collect();
    assert_eq!(
        attrs,
        [
            ("id", "a"),
            ("style", "width:30px;height:5px"),
            ("title", "t"),
            ("xlink:title", "x")
        ]
    );
    assert_eq!(
        styled.tree.get_attribute(a, "style"),
        Some("width:10px;height:5px")
    );
}

#[test]
fn text_sources_keep_their_handle_and_lossy_text() {
    let mut styled = Styled::new("<body><p id=p></p></body>");
    let p = styled.el("p");
    let text = styled.tree.create_text_node_utf16(&[0x61, 0xD800]);
    styled.tree.append_child(p, text);
    styled.children = light_children(&styled.tree);
    let (_, nodes) = styled
        .run(&[], &[], &|_| Ok(0), |nodes| {
            Ok(find(nodes, p).unwrap().children.clone())
        })
        .unwrap();
    let StyledNode::Text(styled_text) = &nodes[0] else {
        panic!("text expected")
    };
    assert_eq!(styled_text.text, "a\u{FFFD}");
    assert_eq!(styled_text.source, Some(text));
}

#[test]
fn declaration_budget_missing_scope_and_embedder_errors_are_reported() {
    let styled = Styled::new("<body><div id=a style='x:FAIL'></div><div id=b></div></body>");
    let (a, b) = (styled.el("a"), styled.el("b"));
    let half = MAX_DECLARATIONS / 2;
    let filler = [crate::style::Declaration {
        property: "height".into(),
        value: "1px".into(),
        important: false,
    }];
    let big = PreMatched {
        depth: 0,
        declarations: std::iter::repeat_n(filler[0].clone(), half).collect(),
        targets: rule("", &[a, b], (0, 0, 0)).targets,
    };
    let one = rule("height:2px", &[b], (0, 0, 0));
    #[allow(clippy::items_after_statements)] // local helper declared next to its only use
    fn author(rules: Vec<Option<&PreMatched>>) -> [OriginRules<'_>; 1] {
        [OriginRules {
            origin: CascadeOrigin::Author,
            rules,
        }]
    }
    let ok = |_: &mut [StyledNode]| Ok(());
    let depth = |_: Handle| Ok(0);
    assert_eq!(
        styled
            .run(&author(vec![Some(&big), Some(&one)]), &[], &depth, ok)
            .err()
            .unwrap(),
        LiveError::DeclarationBudget
    );
    assert_eq!(
        styled
            .run(&author(vec![Some(&one), None]), &[], &depth, ok)
            .err()
            .unwrap(),
        LiveError::MissingScope
    );
    // Within budget, the inline parser's own error surfaces verbatim.
    assert_eq!(
        styled
            .run(&author(vec![Some(&big)]), &[], &depth, ok)
            .err()
            .unwrap(),
        LiveError::Embedder("inline parse failed".into())
    );
    assert_eq!(
        styled
            .run(&[], &[(a, "height:1px")], &|_| Err("no scope".into()), ok)
            .err()
            .unwrap()
            .to_string(),
        "no scope"
    );
    let (_, ()) = styled.run(&[], &[(a, "height:1px")], &depth, ok).unwrap();
    assert_eq!(
        styled
            .run(&[], &[(a, "height:1px")], &depth, |_| Err::<(), _>(
                "hook".into()
            ))
            .err()
            .unwrap(),
        LiveError::Embedder("hook".into())
    );
}

#[test]
fn the_hook_sees_the_whole_styled_forest_before_layout() {
    let styled = Styled::new(
        "<body style='margin:0'><div id=a style='width:10px;height:10px'></div></body>",
    );
    let a = styled.el("a");
    let (snapshot, seen) = styled
        .run(&[], &[], &|_| Ok(0), |nodes| {
            let element = find(nodes, a).cloned();
            // A hook may rewrite used styles (an embedder's zoom).
            #[allow(clippy::items_after_statements)] // local helper declared next to its only use
            fn widen(nodes: &mut [StyledNode], a: Handle) {
                for node in nodes {
                    if let StyledNode::Element(element) = node {
                        if element.source == Some(a) {
                            // Chrome's `html.css` `div { display: block }`
                            // (miaskiewicz/turbo-dom#375): this test builds its origins
                            // without `LIVE_UA`, so the rewritten used style sets block.
                            element.style = crate::ComputedStyle::from_pairs([
                                ("display", "block"),
                                ("width", "20px"),
                                ("height", "10px"),
                            ]);
                        }
                        widen(&mut element.children, a);
                    }
                }
            }
            widen(nodes, a);
            Ok(element.is_some())
        })
        .unwrap();
    assert!(seen);
    assert_eq!(border(&snapshot, a), (20.0, 10.0));
}

// miaskiewicz/turbo-dom#395: the surf-level oracle. A CSSOM inline override on a
// styled element must drive layout even when the embedder supplies no UA origin
// — the live style pass has to recognise a known HTML block tag's default
// `display: block` the way `test_support::ensure_default_display` does. Pre-0.8.0
// the implicit default already did this; after #375 flipped the default to
// `inline`, surf's captured `Composition` (which carries no UA rules in the
// budget-test shape) saw every `div` collapse to zero. The border box of `a`
// must be `(30, 5)` (the override replaces the existing style attribute) and
// `b` must be `(200, 0)` (no style attribute, no override applied, but a block
// div fills the viewport).
#[test]
fn inline_override_replaces_only_an_existing_style_attribute_395() {
    let styled = Styled::new(
        "<body style='margin:0'><div id=a style='width:10px;height:5px'></div><div id=b></div></body>",
    );
    let (a, b) = (styled.el("a"), styled.el("b"));
    let overrides = [(a, "width:30px;height:5px"), (b, "width:40px;height:5px")];
    let (snapshot, ()) = styled.run(&[], &overrides, &|_| Ok(0), |_| Ok(())).unwrap();
    assert_eq!(border(&snapshot, a), (30.0, 5.0));
    // `b` has no `style` attribute, so the override must not apply: a block div
    // takes the container width with auto (zero) content height.
    assert_eq!(border(&snapshot, b), (200.0, 0.0));
    // The DOM itself is never rewritten.
    assert_eq!(
        styled.tree.get_attribute(a, "style"),
        Some("width:10px;height:5px")
    );
    assert_eq!(styled.tree.get_attribute(b, "style"), None);
}

/// turbo-dom R1 (expert H2 + meshde): #395's `ensure_default_display` fix covered
/// only the block-tag list. The same regression — a surf-level inline override on
/// a styled element collapsing the border box to `(0, 0)` because the embedder
/// supplied no UA origin — occurs for every HTML tag whose Chrome `html.css`
/// default display is not `inline`: `<li>` (`list-item`), form controls
/// (`inline-block`: `<input>`, `<button>`, `<select>`, `<textarea>`, `<progress>`,
/// `<meter>`), and the table family (`<table>`, `<tr>`, `<td>`, `<th>`, `<thead>`,
/// `<tbody>`, `<tfoot>`, `<caption>`). Each tag with a width/height override must
/// honour the override under the live-input path with no UA origin supplied.
///
/// Review R2 layout M5 tightens this test: assert the resolved `Display`
/// variant too (not just the inline-override width), so the dead-string
/// regression R2 H2 flagged — `<tbody>` / `<col>` / `<colgroup>` falling
/// through to `Display::Block` — fails loudly next time instead of masking
/// the width assertion.
#[test]
fn inline_override_applies_to_every_non_inline_html_tag_default() {
    use crate::layout::value::{display_of, Display};
    // Non-inline HTML tags whose Chrome UA default is not `inline`. Each carries
    // a seed `style` attribute so `inline_style` picks up the override (mirrors
    // the #395 oracle: a surf page's CSSOM override only lands on an element
    // whose `style` attribute already exists). The <ul> wraps <li> so list-item
    // layout runs under a block ancestor. The <tbody> / <col> / <colgroup>
    // rows cover the R2 H2 variants that previously fell through to
    // `Display::Block` end-to-end.
    let styled = Styled::new(
        "<body style='margin:0'>\
         <ul style='margin:0;padding:0'><li id=li style='width:0;height:0'></li></ul>\
         <table id=table style='border-spacing:0;width:0;height:0'>\
           <colgroup id=colgroup style='width:0'><col id=col style='width:0'></colgroup>\
           <thead id=thead style='height:0'><tr id=trhead style='height:0'><th id=th style='padding:0'></th></tr></thead>\
           <tbody id=tbody style='height:0'><tr id=tr style='height:0'><td id=td style='padding:0'></td></tr></tbody>\
           <tfoot id=tfoot style='height:0'><tr id=trfoot style='height:0'><td id=tdfoot style='padding:0'></td></tr></tfoot>\
           <caption id=caption style='padding:0'></caption>\
         </table>\
         <input id=input style='padding:0;border:0'>\
         <button id=button style='padding:0;border:0'></button>\
         <select id=select style='padding:0;border:0'></select>\
         <textarea id=textarea style='padding:0;border:0'></textarea>\
         <progress id=progress style='padding:0'></progress>\
         <meter id=meter style='padding:0'></meter>\
         </body>",
    );
    // (id, expected Display variant). The width/height overrides below still
    // go through border(&snapshot, _) when the fragment has a BorderBox entry;
    // tags that do not produce a BorderBox fragment (col / colgroup / the
    // internal table groups outside a caption-bearing table wrapper) are
    // kept to the `Display` assertion so the variant fix is still pinned
    // without re-baselining.
    let cases: &[(&str, Display)] = &[
        ("li", Display::ListItem),
        ("table", Display::Table),
        ("colgroup", Display::TableColumnGroup),
        ("col", Display::TableColumn),
        ("thead", Display::TableHeaderGroup),
        ("tbody", Display::TableRowGroup),
        ("tfoot", Display::TableFooterGroup),
        ("tr", Display::TableRow),
        ("trhead", Display::TableRow),
        ("trfoot", Display::TableRow),
        ("td", Display::TableCell),
        ("tdfoot", Display::TableCell),
        ("th", Display::TableCell),
        ("caption", Display::TableCaption),
        ("input", Display::InlineBlock),
        ("button", Display::InlineBlock),
        ("select", Display::InlineBlock),
        ("textarea", Display::InlineBlock),
        ("progress", Display::InlineBlock),
        ("meter", Display::InlineBlock),
    ];
    let handles: Vec<_> = cases
        .iter()
        .map(|(id, want)| (*id, styled.el(id), *want))
        .collect();
    // Each element already has a `style` attribute (so `inline_override` picks
    // up the override).
    for (id, h, _) in &handles {
        assert!(
            styled.tree.get_attribute(*h, "style").is_some(),
            "{id}: seed style attribute must exist for the override to land",
        );
    }
    let decl = "width:30px;height:5px";
    let overrides: Vec<(Handle, &str)> = handles.iter().map(|(_, h, _)| (*h, decl)).collect();
    // Pull every target's resolved style back through the StyledNode tree hook.
    let targets: Vec<Handle> = handles.iter().map(|(_, h, _)| *h).collect();
    let (snapshot, resolved) = styled
        .run(&[], &overrides, &|_| Ok(0), |nodes| {
            let mut out = Vec::new();
            for h in &targets {
                let el = find(nodes, *h).ok_or_else(|| "no styled element".to_string())?;
                out.push(el.style.clone());
            }
            Ok(out)
        })
        .unwrap();
    for ((id, h, want), style) in handles.iter().zip(resolved.iter()) {
        // R2 M5: the Display variant must be exactly what the Chrome keyword
        // resolved to — a regression that drops the match arm for a new
        // `table-*` keyword would re-land on Block and fail loudly here.
        assert_eq!(
            display_of(style),
            *want,
            "{id}: Display variant mismatch (specified_display match arm missing?)",
        );
        // If the element produces a border-box fragment, assert the inline
        // override still applies to its width — the R1 H2 width guarantee.
        if snapshot
            .source(super::source_id(DOCUMENT, *h))
            .and_then(|s| {
                s.fragment_indices
                    .iter()
                    .map(|&i| &snapshot.fragments()[i])
                    .find(|f| f.kind == GeometryKind::BorderBox)
            })
            .is_some()
        {
            let (w, _) = border(&snapshot, *h);
            assert_eq!(w, 30.0, "{id}: inline override must apply (width = 30 px)");
        }
    }
}

/// Review R2 layout H1: Chrome's UA has `input[type=hidden] { display: none }`.
/// `ensure_default_display` is tag-only and gave every `<input>` `inline-block`,
/// so a surf-level `<input type=hidden>` under the live-input path (no UA
/// origin) rendered its default text-field box. Honour the attribute.
#[test]
fn input_type_hidden_resolves_to_display_none_in_the_live_input_path() {
    use crate::layout::value::{display_of, Display};
    let styled = Styled::new(
        "<body style='margin:0'>\
         <input id=plain style='padding:0;border:0'>\
         <input id=hidden type=hidden>\
         <input id=hidden_mixed TYPE='Hidden'>\
         <input id=text type=text>\
         </body>",
    );
    let targets: Vec<Handle> = ["plain", "hidden", "hidden_mixed", "text"]
        .iter()
        .map(|id| styled.el(id))
        .collect();
    let (_, resolved) = styled
        .run(&[], &[], &|_| Ok(0), |nodes| {
            let mut out = Vec::new();
            for h in &targets {
                out.push(find(nodes, *h).unwrap().style.clone());
            }
            Ok(out)
        })
        .unwrap();
    assert_eq!(
        display_of(&resolved[0]),
        Display::InlineBlock,
        "input: plain"
    );
    assert_eq!(
        display_of(&resolved[1]),
        Display::None,
        "input[type=hidden]: display must be none"
    );
    assert_eq!(
        display_of(&resolved[2]),
        Display::None,
        "input[TYPE=Hidden]: attribute match is case-insensitive"
    );
    assert_eq!(
        display_of(&resolved[3]),
        Display::InlineBlock,
        "input[type=text]: unchanged"
    );
}

/// Review R3 M5: Chrome's UA `input[type=hidden] { display: none }` has
/// attribute specificity (0, 1, 1), which beats an author `input { display:
/// block }` (0, 0, 1). The prior R2 H1 continuation fallback stamped
/// `display: none` only when the computed `display` was absent or the
/// `inline-block` from `ensure_default_display` — so an author rule that
/// set `display` to `block` / `flex` / `grid` left the hidden input
/// visible, diverging from Chrome. The fix drops the narrow guard so the
/// fallback stamps `display: none` regardless of the current computed
/// value: it represents the UA rule, which outranks author `input { ... }`.
#[test]
fn input_type_hidden_overrides_author_display_block_in_live_path() {
    use crate::layout::value::{display_of, Display};
    // An author inline style sets display: block on an input[type=hidden].
    // Chrome's UA rule (specificity (0,1,1)) beats the author's tag-only
    // inline (which stays in the author origin as a tag rule once parsed —
    // and even as an inline it ties on origin but loses on attribute
    // specificity to a UA [type=hidden] rule). The engine's live fallback
    // must honour that.
    let styled = Styled::new(
        "<body style='margin:0'>\
         <input id=auth_block type=hidden style='display:block'>\
         <input id=auth_flex type=hidden style='display:flex'>\
         </body>",
    );
    let targets: Vec<Handle> = ["auth_block", "auth_flex"]
        .iter()
        .map(|id| styled.el(id))
        .collect();
    let (_, resolved) = styled
        .run(&[], &[], &|_| Ok(0), |nodes| {
            let mut out = Vec::new();
            for h in &targets {
                out.push(find(nodes, *h).unwrap().style.clone());
            }
            Ok(out)
        })
        .unwrap();
    assert_eq!(
        display_of(&resolved[0]),
        Display::None,
        "input[type=hidden] with author display:block must still be none \
         — Chrome's UA rule outranks the author `input` rule"
    );
    assert_eq!(
        display_of(&resolved[1]),
        Display::None,
        "input[type=hidden] with author display:flex must still be none"
    );
}

#[test]
fn snapshot_errors_pass_through() {
    let styled = Styled::new("<body></body>");
    let provider = |h: Handle| styled.children.get(&h).map_or(&[][..], Vec::as_slice);
    let capture = capture_light(&styled.tree, &styled.children);
    let style = LiveStyle {
        tree: live(&styled.tree, &provider),
        origins: &[],
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let error = snapshot(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &SnapshotInputs {
            width: f32::NAN,
            height: 10.0,
            fonts: &fonts,
            images: &images,
        },
        &mut Diagnostics::default(),
    )
    .err()
    .unwrap();
    assert!(matches!(error, LiveError::Snapshot(_)));
    assert_eq!(
        error.to_string(),
        "native HTML viewport dimensions must be finite and non-negative"
    );
}

#[test]
fn hidden_presentation_in_live_style_respects_html_state_and_author_origin() {
    use crate::layout::value::{display_of, Display};
    let styled = Styled::new("<body><button id=hidden hidden></button><button id=until hidden=UNTIL-FOUND></button><embed id=embed hidden><svg><g id=svg hidden></g></svg><button id=author hidden style='display:block'></button></body>");
    let (_, values) = styled
        .run(&[], &[], &|_| Ok(0), |nodes| {
            Ok(["hidden", "until", "embed", "svg", "author"]
                .map(|id| display_of(&find(nodes, styled.el(id)).unwrap().style)))
        })
        .unwrap();
    assert_eq!(
        values,
        [
            Display::None,
            Display::InlineBlock,
            Display::Inline,
            Display::Inline,
            Display::Block
        ]
    );
}

#[test]
fn host_layer_positions_rank_rules_and_preserve_hints() {
    let tree = Tree::parse("<table id=x width=50></table>");
    let target = tree.get_element_by_id("x").unwrap();
    let children = light_children(&tree);
    let capture = capture_light(&tree, &children);
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let make_rule = |css: &str| PreMatched {
        depth: 0,
        declarations: parse_declarations(css),
        targets: vec![MatchedTarget {
            source: source_id(DOCUMENT, target),
            specificity: (1, 0, 0),
        }],
    };
    let first = make_rule("width:20px; color:red");
    let second = make_rule("width:30px; color:revert-layer");
    let origins = [OriginRules {
        origin: crate::style::CascadeOrigin::Author,
        rules: vec![Some(&first), Some(&second)],
    }];
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let styled_sources =
        super::style::style_with_layers(&style, &capture, Some(&[vec![Some(0), Some(1)]])).unwrap();
    let styles = super::testing::collect(&styled_sources);
    let resolved = &styles[&source_id(DOCUMENT, target)].style;
    assert_eq!(resolved.get("width"), Some("30px"));
    assert_eq!(resolved.get("color"), Some("red"));
    let styled_sources =
        super::style::style_with_layers(&style, &capture, Some(&[vec![Some(0), Some(0)]])).unwrap();
    let styles = super::testing::collect(&styled_sources);
    assert_eq!(
        styles[&source_id(DOCUMENT, target)].style.get("width"),
        Some("30px")
    );
    let ranks = [vec![Some(1), Some(0)]];
    let layers = LiveLayerPositions {
        origins: &ranks,
        context_sources: &[],
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let (_, layered_styles) = snapshot_with_layer_positions_no_generated_content(
        &style,
        &capture,
        &LiveOptions { layout_scale: 2.0 },
        &layers,
        |styled| Ok(super::testing::collect(styled)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    assert_eq!(
        layered_styles[&source_id(DOCUMENT, target)]
            .style
            .get("width"),
        Some("20px")
    );
    assert!(matches!(
        super::style::style_with_layers(&style, &capture, Some(&[])),
        Err(LiveError::Embedder(_))
    ));
    assert!(matches!(
        super::style::style_with_layers(&style, &capture, Some(&[vec![Some(usize::MAX), None]])),
        Err(LiveError::Embedder(_))
    ));
}

fn grid_snapshot_with_proof(html: &str) -> Result<LayoutSnapshot, LiveError> {
    grid_snapshot_with_proof_and_styles(html).map(|(snapshot, _)| snapshot)
}

#[test]
fn vertical_fixed_0812_geometry_matches_independent_chrome158() {
    use crate::cssom_view::{hit, metrics};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-vertical-0812-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-vertical-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 240);
    let mut failures = Vec::new();
    for case in oracle["cases"].as_array().unwrap() {
        let owner = format!("display:{};position:absolute;left:40px;top:30px;width:100px;height:80px;writing-mode:{};direction:{};transform:{};transform-origin:0 0;overflow:hidden",case["display"].as_str().unwrap(),case["mode"].as_str().unwrap(),case["direction"].as_str().unwrap(),case["transform"].as_str().unwrap());
        let child = format!(
            "position:fixed;{};width:20px;height:10px",
            case["inset"].as_str().unwrap()
        );
        let html = format!("<!doctype html><body style='margin:0;font:16px/18px Arial'><div id=p style='{owner}'><div id=c style='{child}'></div></div><div id=unrelated>text</div></body>");
        let (snapshot, styles) = match grid_snapshot_with_proof_and_styles(&html) {
            Ok(value) => value,
            Err(error) => {
                failures.push(format!("{owner};{child}: {error:?}"));
                continue;
            }
        };
        let tree = Tree::parse(&html);
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (name, key) in [("p", "parent"), ("c", "child")] {
            let rect = metrics::element_geometry(&snapshot, id(name))
                .unwrap()
                .bounds;
            let got = [rect.x, rect.y, rect.width, rect.height];
            let want = case[key].as_array().unwrap();
            assert!(
                got.into_iter()
                    .zip(want)
                    .all(|(a, b)| (f64::from(a) - b.as_f64().unwrap()).abs() < 0.001),
                "{case}: {name} got{got:?}"
            );
        }
        let r = case["child"].as_array().unwrap();
        let point = [
            r[0].as_f64().unwrap() + r[2].as_f64().unwrap() / 2.0,
            r[1].as_f64().unwrap() + r[3].as_f64().unwrap() / 2.0,
        ];
        let hits = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).unwrap();
        assert_eq!(hits.first() == Some(&id("c")), case["hit"] == "c", "{case}");
        assert!(metrics::element_geometry(&snapshot, id("unrelated")).is_ok());
    }
    assert!(
        failures.is_empty(),
        "{} refused controls; first: {}",
        failures.len(),
        failures.first().map_or("", String::as_str)
    );
}

#[test]
fn vertical_fixed_0812_rejects_stale_style_and_source_witnesses() {
    use crate::cssom_view::scroll;
    use std::collections::BTreeMap;
    let html = "<!doctype html><body style='margin:0'><div id=p style='position:absolute;left:40px;top:30px;width:100px;height:80px;writing-mode:vertical-rl;transform:translate(10px,20px);overflow:hidden'><div id=c style='position:fixed;left:5px;top:7px;width:20px;height:10px'></div></div></body>";
    let tree = Tree::parse(html);
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let (snapshot, original) = grid_snapshot_with_proof_and_styles(html).unwrap();
    let fixed = id("c");
    assert!(scroll::scroll_translation(&snapshot, &original, fixed, &BTreeMap::new()).is_ok());
    for (name, property, value) in [
        ("p", "writing-mode", "vertical-lr"),
        ("p", "width", "120px"),
        ("p", "transform", "translate(11px,20px)"),
        ("p", "font-size", "20px"),
        ("c", "left", "6px"),
    ] {
        let (_, mut styles) = grid_snapshot_with_proof_and_styles(html).unwrap();
        styles
            .get_mut(&id(name))
            .unwrap()
            .style
            .set(property, value.into());
        assert!(
            scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_err(),
            "changed {name}/{property} cannot reuse the old proof"
        );
    }
    let (_, mut styles) = grid_snapshot_with_proof_and_styles(html).unwrap();
    styles.get_mut(&fixed).unwrap().parent = None;
    assert!(scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_err());
    let (_, mut styles) = grid_snapshot_with_proof_and_styles(html).unwrap();
    styles.remove(&fixed);
    assert!(scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_err());
    assert!(scroll::scroll_translation(&snapshot, &original, fixed, &BTreeMap::new()).is_ok());
}

fn grid_snapshot_with_proof_and_styles(
    html: &str,
) -> Result<(LayoutSnapshot, crate::cssom_view::scroll::SourceStyles), LiveError> {
    let tree = Tree::parse(html);
    let children = light_children(&tree);
    grid_snapshot_for_tree_and_children(&tree, &children)
}

fn grid_snapshot_for_tree_and_children(
    tree: &Tree,
    children: &HashMap<Handle, Vec<Handle>>,
) -> Result<(LayoutSnapshot, crate::cssom_view::scroll::SourceStyles), LiveError> {
    let captured = capture_light(tree, children);
    let matched = super::testing::prematch(tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    // Text controls need caller fonts without bundled-fonts.
    let fonts = crate::test_support::fixture_fonts();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
}

#[test]
fn transformed_flex_and_grid_containers_match_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-formatting-owner-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-formatting-owner-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 400);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][1].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn literal_flex_factors_match_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-factors-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-factors-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 922);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][1].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn flex_many_items_match_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-many-items-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/flex-many-items-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 6);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][1].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn flex_column_many_items_match_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-column-many-items-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-column-many-items-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 6);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][1].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn flex_order_reorders_row_column_and_wrap_against_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-order-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-order-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 6);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][1].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn grid_gap_shorthand_cascade_matches_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-grid-gap-cascade-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-grid-gap-cascade-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 18);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        let parent_style = &styles.get(&id("g")).unwrap().style;
        for (property, axis) in [("row-gap", "row"), ("column-gap", "column")] {
            assert_eq!(
                parent_style.get(property).unwrap_or("normal"),
                case["computed"][axis].as_str().unwrap(),
                "{case}"
            );
        }

        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][1].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn grid_track_proofs_retain_non_css_whitespace() {
    for (property, value) in [
        ("grid-template-rows", "20px"),
        ("grid-auto-rows", "20px"),
        ("grid-auto-columns", "auto"),
        ("grid-auto-flow", "row"),
    ] {
        let css = format!("{property}:{value}\u{a0}");
        let declarations = parse_declarations(&css);
        assert_eq!(declarations[0].value, format!("{value}\u{a0}"));
        let html = format!("<!doctype html><body><div style='display:grid;width:100px;grid-template-columns:50px 50px;{css}'><div style='width:50px;height:80px'></div><div style='width:50px;transform:translate(1px,0)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div></div></body>");
        assert!(grid_snapshot_with_proof(&html).is_err(), "{css}");
    }
}

#[test]
fn relative_grid_item_widths_match_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-grid-relative-width-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-grid-relative-width-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 645);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        if case["unsupported"] == true {
            assert!(grid_snapshot_with_proof(html).is_err(), "{case}");
            continue;
        }
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][1].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn inline_formatting_owners_bind_their_full_ancestry() {
    use crate::cssom_view::scroll;
    use std::collections::BTreeMap;
    for (display, tracks, width) in [
        ("inline-flex", "", "50px"),
        ("inline-grid", "grid-template-columns:100px;", "auto"),
    ] {
        let html = |extra| {
            format!("<!doctype html><body style='margin:0'><div id=o style='position:absolute;left:40px;top:30px'><div style='display:{display};width:100px;height:auto;{tracks}'><div style='width:{width};height:80px;transform:translate(1px,2px)'><div id=f style='position:fixed;left:5px;top:7px;width:20px;height:10px'></div></div></div>{extra}</div></body>")
        };
        let input = html("");
        let tree = Tree::parse(&input);
        let (snapshot, mut styles) = grid_snapshot_with_proof_and_styles(&input)
            .unwrap_or_else(|e| panic!("{display}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        styles
            .get_mut(&id("o"))
            .unwrap()
            .style
            .set("font-size", "20px".into());
        assert!(scroll::scroll_translation(&snapshot, &styles, id("f"), &BTreeMap::new()).is_err());
        assert!(grid_snapshot_with_proof(&html("<span>x</span>")).is_err());
    }
}

#[test]
fn wrapped_flex_factor_bounds_keep_native_weights_finite() {
    for (width, factor) in [("100px", "flex-grow:3e38"), ("10px", "flex-shrink:3e38")] {
        let html = format!("<!doctype html><body style='margin:0'><div style='display:flex;flex-wrap:wrap;width:{width};height:auto'><div style='width:40px;height:20px;{factor}'></div><div style='width:40px;height:20px;{factor};transform:translate(1px,2px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div></div></body>");
        assert!(grid_snapshot_with_proof(&html).is_err(), "{factor}");
    }
}

#[test]
fn literal_wrapping_flex_lines_match_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-wrap-general-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-wrap-general-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 907);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        if case["unsupported"] == true {
            assert!(grid_snapshot_with_proof(html).is_err(), "{case}");
            continue;
        }
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["g", "p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][2].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn implicit_grid_rows_preserve_fixed_item_frames() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-grid-implicit-rows-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-grid-implicit-rows-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 2298);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        if case["unsupported"] == true {
            assert!(grid_snapshot_with_proof(html).is_err(), "{case}");
            continue;
        }
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["g", "p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][2].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn formatting_whitespace_preserves_fixed_owner_source_paths() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-formatting-whitespace-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-formatting-whitespace-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 43);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        if case["unsupported"] == true {
            assert!(grid_snapshot_with_proof(html).is_err(), "{case}");
            continue;
        }
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["p", "f"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][1].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            assert_eq!(
                hits.first() == Some(&id("f")),
                case[sample]["hit"] == "f",
                "{case}: {sample}"
            );
        }
        if case["kind"] == "flex" && case["count"] == 2 {
            let mut changed = styles;
            changed
                .get_mut(&id("s0"))
                .unwrap()
                .style
                .set("width", "41px".to_owned());
            assert!(
                scroll::scroll_translation(&snapshot, &changed, id("f"), &BTreeMap::new()).is_err()
            );
            if case["leafWidth"].as_u64().is_some() {
                changed
                    .get_mut(&id("s0"))
                    .unwrap()
                    .style
                    .set("width", "40px".to_owned());
                changed
                    .get_mut(&id("l0"))
                    .unwrap()
                    .style
                    .set("width", "36px".to_owned());
                assert!(
                    scroll::scroll_translation(&snapshot, &changed, id("f"), &BTreeMap::new())
                        .is_err()
                );
            }
        }
    }
}

#[test]
fn grid_fixed_owner_rejects_unproven_profiles_even_with_host_proof() {
    let parent = "display:grid;width:50px;grid-template-columns:50px";
    let item = "width:100px;height:80px;transform:translate(1px,0)";
    let fixed = "position:fixed;left:50%;top:50%;width:20%;height:50%";
    let check = |parent: &str, item: &str, fixed: &str| {
        let html = format!("<!doctype html><body><div style='{parent}'><div style='{item}'><div style='{fixed}'></div></div></div></body>");
        assert!(
            grid_snapshot_with_proof(&html).is_err(),
            "{parent} / {item} / {fixed}"
        );
    };
    for suffix in [
        "grid-template-columns:auto",
        "grid-template-columns:50PX",
        "grid-template-columns:50px 50px",
        "width:60px",
        "height:80px",
        "gap:1px",
        "padding:1px",
        "align-items:center",
        "direction:rtl",
        "writing-mode:vertical-rl",
        "position:relative",
        "overflow:hidden",
        "--x:50px;grid-template-columns:var(--x)",
        "grid-template:auto / 50px",
    ] {
        check(&format!("{parent};{suffix}"), item, fixed);
    }
    for suffix in [
        "margin:1px",
        "padding:1px",
        "border:1px solid red",
        "position:relative",
        "float:left",
        "align-self:center",
        "grid-column:1",
        "direction:rtl",
        "writing-mode:vertical-rl",
        "transform-style:preserve-3d",
        "transform:rotate(0deg)",
        "opacity:0.5",
        "--w:100px;width:var(--w)",
    ] {
        check(parent, &format!("{item};{suffix}"), fixed);
    }
    for suffix in [
        "inset-inline-start:5px",
        "transform:translate(1px)",
        "filter:blur(1px)",
        "opacity:0.5",
        "left:calc(1px + 2px)",
        "--x:5px;left:var(--x)",
    ] {
        check(parent, item, &format!("{fixed};{suffix}"));
    }
    let html = format!("<!doctype html><body><div style='display:flex'><div style='{parent}'><div style='{item}'><div style='{fixed}'></div></div></div></div></body>");
    assert!(grid_snapshot_with_proof(&html).is_err());
}

#[test]
fn grid_capture_witness_bounds_deep_trees_without_blocking_ordinary_layout() {
    let outer = "<div>".repeat(130);
    let close = "</div>".repeat(130);
    let plain = format!("<!doctype html><body>{outer}<div></div>{close}</body>");
    assert!(grid_snapshot_with_proof(&plain).is_ok());
    let grid = format!("<!doctype html><body>{outer}<div style='display:grid;width:50px;grid-template-columns:50px'><div style='width:100px;height:80px;transform:translate(1px,0)'><div style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div></div></div>{close}</body>");
    assert!(grid_snapshot_with_proof(&grid).is_err());
}

#[test]
fn host_evidence_grid_fixed_item_probe() {
    let tree = Tree::parse("<!doctype html><body style='margin:0'><div id=g style='display:grid;width:50px;grid-template-columns:50px'><div id=p style='width:100px;height:80px;transform:translate(1px,0)'><div id=f style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let (snapshot, ()) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    for (name, expected) in [
        ("p", [1.0, 0.0, 100.0, 80.0]),
        ("f", [51.0, 40.0, 20.0, 40.0]),
    ] {
        let source = snapshot
            .source(source_id(DOCUMENT, tree.get_element_by_id(name).unwrap()))
            .unwrap();
        let rect = source
            .fragment_indices
            .iter()
            .map(|&i| &snapshot.fragments()[i])
            .find(|f| f.kind == GeometryKind::BorderBox)
            .unwrap()
            .transformed_bounds;
        assert_eq!(
            [rect.x, rect.y, rect.width, rect.height],
            expected,
            "{name}"
        );
    }
}

#[test]
fn host_evidence_grid_geometry_scroll_and_hit_match_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-grid-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-grid-chrome-control.mjs"
            ))
        )
    );
    let tree = Tree::parse("<!doctype html><body style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=g style='display:grid;width:50px;grid-template-columns:50px'><div id=p style='width:100px;height:80px;overflow:hidden;transform:translate(1px,0)'><div id=f style='position:fixed;left:75%;top:75%;width:30%;height:50%'></div><div id=a style='position:absolute;left:5px;top:7px;width:20px;height:10px'></div></div></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    assert!(snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default()
    )
    .is_err());
    for mode in ["missing", "foreign", "duplicate", "duplicate-path"] {
        let mut bad = captured.clone();
        let fixed_id = source_id(DOCUMENT, tree.get_element_by_id("f").unwrap());
        let index = bad
            .identities
            .iter()
            .position(|identity| identity.id == fixed_id)
            .unwrap();
        match mode {
            "missing" => {
                bad.identities.remove(index);
            }
            "foreign" => {
                bad.identities[index].id =
                    source_id(DOCUMENT + 1, tree.get_element_by_id("f").unwrap());
            }
            "duplicate-path" => bad.identities[index].path = bad.identities[0].path.clone(),
            _ => bad.identities[index].id = bad.identities[0].id,
        }
        assert!(
            snapshot_with_stacking_contexts_no_generated_content(
                &style,
                &bad,
                &LiveOptions { layout_scale: 1.0 },
                &[],
                |_| Ok(()),
                &inputs,
                &mut Diagnostics::default()
            )
            .is_err(),
            "{mode}"
        );
    }
    let owner_handle = tree.get_element_by_id("p").unwrap();
    let changed = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| {
            fn swap(nodes: &mut [StyledNode], owner: Handle) {
                for node in nodes {
                    let StyledNode::Element(element) = node else {
                        continue;
                    };
                    if element.source == Some(owner) {
                        element.children.swap(0, 1);
                    }
                    swap(&mut element.children, owner);
                }
            }
            swap(nodes, owner_handle);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(matches!(
        changed,
        Err(LiveError::Snapshot(SvgSnapshotError::Text(
            crate::layout_snapshot::TextSnapshotError::Snapshot(
                crate::layout_snapshot::SnapshotError::UnsupportedFixedContainingBlock
            )
        )))
    ));
    let changed = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| {
            fn replace(nodes: &mut [StyledNode], owner: Handle) {
                for node in nodes {
                    let StyledNode::Element(element) = node else {
                        continue;
                    };
                    if element.source == Some(owner) {
                        element.style = crate::ComputedStyle::from_pairs(element.style.iter());
                    }
                    replace(&mut element.children, owner);
                }
            }
            replace(nodes, owner_handle);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(matches!(
        changed,
        Err(LiveError::Snapshot(SvgSnapshotError::Text(
            crate::layout_snapshot::TextSnapshotError::Snapshot(
                crate::layout_snapshot::SnapshotError::UnsupportedFixedContainingBlock
            )
        )))
    ));
    let (snapshot, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("p"), [0.0, 10.0])]);
    for (index, name) in ["g", "p", "f", "a"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snapshot, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snapshot, &styles, source, &offsets).unwrap();
        for (actual, key) in [
            ([rect.x, rect.y, rect.width, rect.height], "initial"),
            (
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
                "scrolled",
            ),
        ] {
            let expected: Vec<f32> = oracle[key][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    let extent = scroll::scroll_metrics(&snapshot, &styles, id("p")).unwrap();
    assert_eq!([extent.width, extent.height], [105, 100]);
    assert_eq!(oracle["extent"], serde_json::json!([105, 100]));
    for (offsets, y) in [(BTreeMap::new(), 95.0), (offsets, 65.0)] {
        assert_eq!(
            hit::elements_at_point(&snapshot, &styles, &offsets, [120.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snapshot, &styles, &offsets, [145.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    assert_eq!(oracle["hits"], serde_json::json!(["f", ""]));
    assert_eq!(oracle["scrolledHits"], serde_json::json!(["f", ""]));
    let fixed = id("f");
    let original = styles.get(&fixed).unwrap().style.clone();
    let replacement = styles.get(&id("a")).unwrap().style.clone();
    styles.get_mut(&fixed).unwrap().style = replacement;
    assert!(scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_err());
    assert!(hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [120.0, 95.0]).is_err());
    styles.get_mut(&fixed).unwrap().style = original;
    let parent = styles.get(&fixed).unwrap().parent;
    styles.get_mut(&fixed).unwrap().parent = None;
    assert!(scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_err());
    styles.get_mut(&fixed).unwrap().parent = parent;
    styles.remove(&fixed);
    assert!(hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), [120.0, 95.0]).is_err());
}

#[test]
fn host_content_evidence_enables_safe_direct_auto_fixed_owner() {
    let tree = Tree::parse("<!doctype html><body style='margin:0'><div style='position:absolute;left:40px;top:30px;width:100px;transform:translate(1px,2px)'><div style='height:80px'></div><div id='target' style='position:fixed;left:5px;top:50%;width:20px;height:50%'></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let options = LiveOptions { layout_scale: 2.0 };
    let default = snapshot(
        &style,
        &captured,
        &options,
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(default.is_err());
    let (result, ()) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &options,
        &[],
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = source_id(DOCUMENT, tree.get_element_by_id("target").unwrap());
    let source = result.source(id).unwrap();
    let rect = source
        .fragment_indices
        .iter()
        .map(|&i| &result.fragments()[i])
        .find(|f| f.kind == GeometryKind::BorderBox)
        .unwrap()
        .transformed_bounds;
    assert_eq!(
        [rect.x, rect.y, rect.width, rect.height],
        [46.0, 72.0, 20.0, 40.0]
    );
    let ranks: Vec<_> = origins
        .iter()
        .map(|origin| vec![None; origin.rules.len()])
        .collect();
    let layers = LiveLayerPositions {
        origins: &ranks,
        context_sources: &[],
    };
    let (layered, ()) = snapshot_with_layer_positions_no_generated_content(
        &style,
        &captured,
        &options,
        &layers,
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let layered_rect = layered
        .source(id)
        .unwrap()
        .fragment_indices
        .iter()
        .map(|&i| &layered.fragments()[i])
        .find(|f| f.kind == GeometryKind::BorderBox)
        .unwrap()
        .transformed_bounds;
    assert_eq!(layered_rect, rect);
}

#[test]
fn host_content_evidence_enables_nested_auto_fixed_chrome158_cases() {
    struct CountingImages(std::cell::Cell<usize>);
    impl crate::ImageResolver for CountingImages {
        fn resolve(&self, _: &str) -> Option<&[u8]> {
            None
        }
        fn intrinsic(&self, _: &str) -> Option<crate::image::Intrinsic> {
            self.0.set(self.0.get() + 1);
            Some(crate::image::Intrinsic::new(10, 10, false))
        }
    }
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-auto-nested-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-auto-nested-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let val = |key| case[key].as_str().unwrap();
        let target = format!(
            "<div id='target' style='position:fixed;left:5px;width:20px;{}'>{}</div>",
            val("fixed"),
            case["targetText"].as_str().unwrap_or("")
        );
        let positioned = if case["direct"] == true {
            target
        } else {
            let flow = case["wrapperFlow"]
                .as_str()
                .map_or_else(String::new, |style| format!("<div style='{style}'></div>"));
            format!("<div style='{}'>{flow}{target}</div>", val("wrapper"))
        };
        let html = format!("<!doctype html><body style='margin:0'><div style='position:absolute;left:40px;top:30px;width:100px;transform:translate(1px,2px);{}'><div style='{}'>{}</div>{positioned}</div><img src='test.png'></body>", val("owner"), val("flow"), case["text"].as_str().unwrap_or(""));
        let html = if let Some(ancestor) = case["ancestor"].as_str() {
            html.replace(
                "<body style='margin:0'>",
                &format!("<body style='margin:0'><div style='{ancestor}'>"),
            )
            .replace("<img src='test.png'>", "</div><img src='test.png'>")
        } else {
            html
        };
        let tree = Tree::parse(&html);
        let children = light_children(&tree);
        let captured = capture_light(&tree, &children);
        let matched = super::testing::prematch(&tree, "", 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: live(&tree, &provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        // Text controls need caller fonts without bundled-fonts.
        let fonts = crate::test_support::fixture_fonts();
        let resolver = CountingImages(std::cell::Cell::new(0));
        let images = ImageCtx {
            resolver: &resolver,
            body_height: None,
        };
        let inputs = SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let options = LiveOptions { layout_scale: 2.0 };
        assert!(snapshot(
            &style,
            &captured,
            &options,
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
        let (snapshot, styles) = snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &captured,
            &options,
            &[],
            |styled| Ok(super::testing::collect(styled)),
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap();
        assert_eq!(resolver.0.get(), 1);
        let target = source_id(DOCUMENT, tree.get_element_by_id("target").unwrap());
        let rect = snapshot
            .source(target)
            .unwrap()
            .fragment_indices
            .iter()
            .map(|&i| &snapshot.fragments()[i])
            .find(|f| f.kind == GeometryKind::BorderBox)
            .unwrap()
            .transformed_bounds;
        for (got, expected) in [rect.x, rect.y, rect.width, rect.height]
            .into_iter()
            .zip(case["rect"].as_array().unwrap())
        {
            assert!(
                (f64::from(got) - expected.as_f64().unwrap()).abs() < 0.001,
                "{case}: got {got}, expected {expected}"
            );
        }
        if case["flow"] == "height:80px"
            || case["flow"] == "height:70px"
            || (case["flow"].as_str().unwrap().starts_with("float:") && rect.height > 0.0)
        {
            let offsets = std::collections::BTreeMap::new();
            assert_eq!(
                crate::cssom_view::hit::elements_at_point(
                    &snapshot,
                    &styles,
                    &offsets,
                    [
                        f64::from(rect.x + rect.width / 2.0),
                        f64::from(rect.y + rect.height / 2.0)
                    ]
                )
                .unwrap()
                .first(),
                Some(&target)
            );
            let offsets = std::collections::BTreeMap::from([(
                crate::cssom_view::scroll::VIEWPORT,
                [0.0, 20.0],
            )]);
            assert_eq!(
                crate::cssom_view::scroll::scroll_translation(&snapshot, &styles, target, &offsets)
                    .unwrap(),
                [0.0, 20.0]
            );
        }
    }
}

#[test]
fn host_content_evidence_rejects_negative_dimensions() {
    for (owner, flow, nested) in [
        ("max-height:-1px", "height:80px", false),
        ("max-height:-1px", "height:80px", true),
        ("", "height:80px;max-height:-1px", true),
        ("width:-1px", "height:80px", false),
        ("", "height:80px;max-width:-1px", false),
        ("", "height:80px;max-width:-1px", true),
    ] {
        let target =
            "<div id='target' style='position:fixed;left:5px;top:50%;width:20px;height:50%'></div>";
        let fixed = if nested {
            format!("<div>{target}</div>")
        } else {
            target.to_owned()
        };
        let html = format!("<!doctype html><body style='margin:0'><div style='position:absolute;left:40px;top:30px;width:100px;{owner};transform:translate(1px,2px)'><div style='{flow}'></div>{fixed}</div></body>");
        let tree = Tree::parse(&html);
        let children = light_children(&tree);
        let captured = capture_light(&tree, &children);
        let matched = super::testing::prematch(&tree, "", 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: live(&tree, &provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let result = snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &captured,
            &LiveOptions { layout_scale: 2.0 },
            &[],
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default(),
        );
        assert!(
            result.is_err(),
            "owner={owner}, flow={flow}, nested={nested}"
        );
    }
}

#[test]
fn live_paint_snapshot_is_opt_in_and_keeps_source_identity() {
    let doc = Styled::new("<body style='margin:0'><div id=a style='width:20px;height:20px;background:red'></div></body>");
    let source = source_id(DOCUMENT, doc.el("a"));
    let (ordinary, ()) = doc.run(&[], &[], &|_| Ok(0), |_| Ok(())).unwrap();
    assert!(ordinary.paint_metadata().is_none());
    let provider = |h: Handle| doc.children.get(&h).map_or(&[][..], Vec::as_slice);
    let capture = capture_light(&doc.tree, &doc.children);
    let style = LiveStyle {
        tree: live(&doc.tree, &provider),
        origins: &[],
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 100.0,
        fonts: &fonts,
        images: &images,
    };
    let (painted, ()) = snapshot_with_paint(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    assert!(painted.paint_metadata().unwrap().supports_component_paint());
    assert_eq!(
        painted.source(source).unwrap().fragment_indices,
        ordinary.source(source).unwrap().fragment_indices
    );
    assert_eq!(
        painted.source(source).unwrap().path,
        ordinary.source(source).unwrap().path
    );
    let mut missing = capture_light(&doc.tree, &doc.children);
    missing.identities.retain(|identity| identity.id != source);
    if let Ok((partial, ())) = snapshot_with_paint(
        &style,
        &missing,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    ) {
        assert!(!partial.paint_metadata().unwrap().supports_component_paint());
    }
    let override_style =
        |node| (node == doc.el("a")).then_some("width:20px;height:20px;filter:blur(1px)");
    let effect_style = LiveStyle {
        inline_override: &override_style,
        ..style
    };
    let (effect, ()) = snapshot_with_paint(
        &effect_style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    assert!(!effect.paint_metadata().unwrap().supports_component_paint());
}

#[test]
fn host_evidence_multi_flex_matches_chrome_and_checks_siblings() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-chrome-control.mjs"
            ))
        )
    );
    let tree=Tree::parse("<body style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=p style='display:flex;width:100px;height:80px'><div id=a style='width:60px;height:80px'></div><div id=b style='width:60px;height:80px;overflow:hidden;transform:translate(1px,0px)'><div id=f style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div><div id=q style='position:absolute;left:5px;top:7px;width:20px;height:10px'></div><div id=z style='position:fixed;left:0;top:250px;width:5px;height:10px'></div></div></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    assert!(snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default()
    )
    .is_err());
    for mode in ["missing", "foreign", "duplicate", "duplicate-path"] {
        let mut bad = captured.clone();
        let index = bad
            .identities
            .iter()
            .position(|v| v.id == source_id(DOCUMENT, tree.get_element_by_id("a").unwrap()))
            .unwrap();
        match mode {
            "missing" => {
                bad.identities.remove(index);
            }
            "foreign" => {
                bad.identities[index].id =
                    source_id(DOCUMENT + 1, tree.get_element_by_id("a").unwrap());
            }
            "duplicate-path" => bad.identities[index].path = bad.identities[0].path.clone(),
            _ => bad.identities[index].id = bad.identities[0].id,
        }
        assert!(
            snapshot_with_stacking_contexts_no_generated_content(
                &style,
                &bad,
                &LiveOptions { layout_scale: 1.0 },
                &[],
                |_| Ok(()),
                &inputs,
                &mut Diagnostics::default()
            )
            .is_err(),
            "{mode}"
        );
    }
    let flex = tree.get_element_by_id("p").unwrap();
    let changed = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| {
            fn swap(nodes: &mut [StyledNode], owner: Handle) {
                for node in nodes {
                    if let StyledNode::Element(element) = node {
                        if element.source == Some(owner) {
                            element.children.swap(0, 1);
                        }
                        swap(&mut element.children, owner);
                    }
                }
            }
            swap(nodes, flex);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(changed.is_err());
    let (snap, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("b"), [0.0, 10.0])]);
    for (index, name) in ["p", "a", "b", "f", "q"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snap, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snap, &styles, source, &offsets).unwrap();
        for (key, actual) in [
            ("initial", [rect.x, rect.y, rect.width, rect.height]),
            (
                "scrolled",
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
            ),
        ] {
            let expected: Vec<f32> = oracle[key]["rects"][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    let extent = scroll::scroll_metrics(&snap, &styles, id("b")).unwrap();
    assert_eq!([extent.width, extent.height], [50, 260]);
    for (offsets, y) in [(BTreeMap::new(), 75.0), (offsets, 45.0)] {
        assert_eq!(
            hit::elements_at_point(&snap, &styles, &offsets, [120.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snap, &styles, &offsets, [142.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    let sibling = id("a");
    let original = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(scroll::scroll_translation(&snap, &styles, id("w"), &BTreeMap::new()).is_ok());
    assert!(hit::elements_at_point(&snap, &styles, &BTreeMap::new(), [120.0, 75.0]).is_err());
    styles.get_mut(&sibling).unwrap().style = original;
    styles.remove(&sibling);
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
}

#[test]
fn multi_flex_fixed_owner_rejects_unproven_profiles() {
    let check = |parent: &str, sibling: &str, owner: &str| {
        let html=format!("<body style='margin:0'><div style='{parent}'><div style='{sibling}'></div><div style='{owner}'><div style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div></div></div></body>");
        assert!(
            grid_snapshot_with_proof(&html).is_err(),
            "{parent} / {sibling} / {owner}"
        );
    };
    let p = "display:flex;width:100px;height:80px";
    let sibling = "width:60px;height:80px";
    let owner = "width:60px;height:80px;transform:translate(1px,0px)";
    for suffix in [
        "flex-wrap:wrap",
        "gap:1px",
        "margin:1px",
        "padding:1px",
        "border:1px solid red",
        "direction:rtl",
        "writing-mode:vertical-rl",
        "overflow:hidden",
        "opacity:0.5",
        "visibility:collapse",
        "flex-flow:row\u{a0}",
        "width:100.015625px",
        "width:10.01px",
    ] {
        check(&format!("{p};{suffix}"), sibling, owner);
    }
    for suffix in [
        "flex:var(--missing,1)",
        // Non-integer / out-of-range `order` keeps the admission closed; the
        // bounded [-100, 100] integer form rides a separate proof.
        "order:1.5",
        "order:101",
        "min-width:0",
        "margin:1px",
        "visibility:collapse",
        "--w:60px;width:var(--w)",
    ] {
        check(p, &format!("{sibling};{suffix}"), owner);
        check(p, sibling, &format!("{owner};{suffix}"));
    }
}

#[test]
fn multi_flex_equal_items_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-chrome158.json"
    ))
    .unwrap();
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let rect = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["count"]
                );
            }
        }
    }
}

#[test]
fn multi_flex_rejects_unaligned_child_percentages_and_remainders() {
    for child in [
        "left:33.3%;top:50%;width:20%;height:50%",
        "left:50%;top:33%;width:20%;height:50%",
        "left:50%;top:50%;width:33.3%;height:50%",
        "left:50%;top:50%;width:20%;height:33%",
        "left:-33.3%;top:50%;width:20%;height:50%",
    ] {
        let html=format!("<body style='margin:0'><div style='display:flex;width:100px;height:80px'><div style='width:60px;height:80px'></div><div style='width:60px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;{child}'></div></div></div></body>");
        assert!(grid_snapshot_with_proof(&html).is_err(), "{child}");
    }
    let html="<body style='margin:0'><div style='display:flex;width:100px;height:80px'><div style='width:40px;height:80px'></div><div style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div><div style='width:40px;height:80px'></div></div></body>";
    assert!(grid_snapshot_with_proof(html).is_err());
}

#[test]
fn multi_flex_rejects_unproven_ancestor_flow_and_translation() {
    let flex="<div style='display:flex;width:100px;height:80px'><div style='width:60px;height:80px'></div><div style='width:60px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div></div></div>";
    for html in [
        format!("<body style='margin:0'><div style='height:10.01px'></div>{flex}</body>"),
        format!("<body style='margin:0'><div style='position:absolute;left:10.01px'>{flex}</div></body>"),
        format!("<body style='margin:0'><div style='transform:translate(1px,0px);height:80px'>{flex}</div></body>"),
        format!("<body style='margin:0'>{}</body>",flex.replace("translate(1px,0px)","translate(0.1px,0px)")),
    ] {
        assert!(grid_snapshot_with_proof(&html).is_err(),"{html}");
    }
}

#[test]
fn empty_flex_items_with_content_proof_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-chrome158.json"
    ))
    .unwrap();
    let html = oracle["plainMarkup"].as_str().unwrap();
    let tree = Tree::parse(html);
    let snapshot = grid_snapshot_with_proof(html).unwrap();
    for (index, name) in ["a", "b"].into_iter().enumerate() {
        let source = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        let r = crate::cssom_view::metrics::element_geometry(&snapshot, source)
            .unwrap()
            .bounds;
        let want: Vec<f32> = oracle["plainRects"][index]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap() as f32)
            .collect();
        assert_eq!([r.x, r.y, r.width, r.height].as_slice(), want);
    }
}

#[test]
fn multi_flex_rejects_malformed_ancestor_frame_whitespace() {
    for (name, space) in [("nbsp", '\u{a0}'), ("vt", '\u{b}')] {
        for property in [
            "padding",
            "padding-left",
            "margin",
            "margin-left",
            "border-width",
            "border-left-width",
        ] {
            let html = format!("<body style='margin:0'><div style='position:absolute;left:40px;top:30px;{property}:10px;{property}:0px{space}'><div style='display:flex;width:100px;height:80px'><div style='width:60px;height:80px'></div><div style='width:60px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div></div></div></div></body>");
            assert!(
                grid_snapshot_with_proof(&html).is_err(),
                "{name} {property}"
            );
        }
    }
    let html="<body style='margin:0'><div style='height:80px;transform:translate(1px,0px);--x:none;transform:var(--x)'><div style='display:flex;width:100px;height:80px'><div style='width:60px;height:80px'></div><div style='width:60px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div></div></div></div></body>";
    assert!(grid_snapshot_with_proof(html).is_err());
}

#[test]
fn malformed_multi_flex_frame_whitespace_matches_chrome_control() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/multi-flex-whitespace-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/multi-flex-whitespace-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        assert_eq!(case["value"], "10px");
        assert!(
            grid_snapshot_with_proof(case["html"].as_str().unwrap()).is_err(),
            "{} {}",
            case["name"],
            case["property"]
        );
    }
}

#[test]
fn multi_flex_unequal_items_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-unequal-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-unequal-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap();
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let rect = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["count"]
                );
            }
        }
    }
}

#[test]
fn multi_flex_unequal_remainders_fail_closed() {
    for (width, first, second) in [(99, 60, 40), (100, 61, 40), (95, 40, 80)] {
        let html=format!("<body style='margin:0'><div style='display:flex;width:{width}px;height:80px'><div style='width:{first}px;height:80px'></div><div style='width:{second}px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div></div></body>");
        assert!(
            grid_snapshot_with_proof(&html).is_err(),
            "{width}/{first}/{second}"
        );
    }
}

#[test]
fn host_evidence_unequal_multi_flex_matches_chrome_and_checks_siblings() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-unequal-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-unequal-chrome-control.mjs"
            ))
        )
    );
    let tree=Tree::parse("<body style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=p style='display:flex;width:90px;height:80px'><div id=a style='width:80px;height:80px'></div><div id=b style='width:40px;height:80px;overflow:hidden;transform:translate(1px,0px)'><div id=f style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div><div id=q style='position:absolute;left:5px;top:7px;width:20px;height:10px'></div><div id=z style='position:fixed;left:0;top:250px;width:5px;height:10px'></div></div></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    assert!(snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default()
    )
    .is_err());
    for mode in ["missing", "foreign", "duplicate", "duplicate-path"] {
        let mut bad = captured.clone();
        let index = bad
            .identities
            .iter()
            .position(|v| v.id == source_id(DOCUMENT, tree.get_element_by_id("a").unwrap()))
            .unwrap();
        match mode {
            "missing" => {
                bad.identities.remove(index);
            }
            "foreign" => {
                bad.identities[index].id =
                    source_id(DOCUMENT + 1, tree.get_element_by_id("a").unwrap());
            }
            "duplicate-path" => bad.identities[index].path = bad.identities[0].path.clone(),
            _ => bad.identities[index].id = bad.identities[0].id,
        }
        assert!(
            snapshot_with_stacking_contexts_no_generated_content(
                &style,
                &bad,
                &LiveOptions { layout_scale: 1.0 },
                &[],
                |_| Ok(()),
                &inputs,
                &mut Diagnostics::default()
            )
            .is_err(),
            "{mode}"
        );
    }
    let flex = tree.get_element_by_id("p").unwrap();
    let changed = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| {
            fn swap(nodes: &mut [StyledNode], owner: Handle) {
                for node in nodes {
                    if let StyledNode::Element(element) = node {
                        if element.source == Some(owner) {
                            element.children.swap(0, 1);
                        }
                        swap(&mut element.children, owner);
                    }
                }
            }
            swap(nodes, flex);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(changed.is_err());
    let (snap, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("b"), [0.0, 10.0])]);
    for (index, name) in ["p", "a", "b", "f", "q"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snap, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snap, &styles, source, &offsets).unwrap();
        for (key, actual) in [
            ("initial", [rect.x, rect.y, rect.width, rect.height]),
            (
                "scrolled",
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
            ),
        ] {
            let expected: Vec<f32> = oracle[key]["rects"][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    let extent = scroll::scroll_metrics(&snap, &styles, id("b")).unwrap();
    assert_eq!([extent.width, extent.height], [30, 260]);
    for (offsets, y) in [(BTreeMap::new(), 75.0), (offsets, 45.0)] {
        assert_eq!(
            hit::elements_at_point(&snap, &styles, &offsets, [120.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snap, &styles, &offsets, [132.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    let sibling = id("a");
    let original = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(scroll::scroll_translation(&snap, &styles, id("w"), &BTreeMap::new()).is_ok());
    assert!(hit::elements_at_point(&snap, &styles, &BTreeMap::new(), [120.0, 75.0]).is_err());
    styles.get_mut(&sibling).unwrap().style = original;
    styles.remove(&sibling);
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
}

#[test]
fn multi_flex_reverse_items_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-reverse-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-reverse-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap();
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let rect = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["count"]
                );
            }
        }
    }
}

#[test]
fn host_evidence_reverse_multi_flex_matches_chrome_and_checks_siblings() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-reverse-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-reverse-chrome-control.mjs"
            ))
        )
    );
    let tree=Tree::parse("<body style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=p style='display:flex;flex-direction:row-reverse;width:90px;height:80px'><div id=a style='width:80px;height:80px'></div><div id=b style='width:40px;height:80px;overflow:hidden;transform:translate(1px,0px)'><div id=f style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div><div id=q style='position:absolute;left:5px;top:7px;width:20px;height:10px'></div><div id=z style='position:fixed;left:0;top:250px;width:5px;height:10px'></div></div></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    assert!(snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default()
    )
    .is_err());
    for mode in ["missing", "foreign", "duplicate", "duplicate-path"] {
        let mut bad = captured.clone();
        let index = bad
            .identities
            .iter()
            .position(|v| v.id == source_id(DOCUMENT, tree.get_element_by_id("a").unwrap()))
            .unwrap();
        match mode {
            "missing" => {
                bad.identities.remove(index);
            }
            "foreign" => {
                bad.identities[index].id =
                    source_id(DOCUMENT + 1, tree.get_element_by_id("a").unwrap());
            }
            "duplicate-path" => bad.identities[index].path = bad.identities[0].path.clone(),
            _ => bad.identities[index].id = bad.identities[0].id,
        }
        assert!(
            snapshot_with_stacking_contexts_no_generated_content(
                &style,
                &bad,
                &LiveOptions { layout_scale: 1.0 },
                &[],
                |_| Ok(()),
                &inputs,
                &mut Diagnostics::default()
            )
            .is_err(),
            "{mode}"
        );
    }
    let flex = tree.get_element_by_id("p").unwrap();
    let changed = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| {
            fn swap(nodes: &mut [StyledNode], owner: Handle) {
                for node in nodes {
                    if let StyledNode::Element(element) = node {
                        if element.source == Some(owner) {
                            element.children.swap(0, 1);
                        }
                        swap(&mut element.children, owner);
                    }
                }
            }
            swap(nodes, flex);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(changed.is_err());
    let (snap, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("b"), [0.0, 10.0])]);
    for (index, name) in ["p", "a", "b", "f", "q"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snap, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snap, &styles, source, &offsets).unwrap();
        for (key, actual) in [
            ("initial", [rect.x, rect.y, rect.width, rect.height]),
            (
                "scrolled",
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
            ),
        ] {
            let expected: Vec<f32> = oracle[key]["rects"][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    let extent = scroll::scroll_metrics(&snap, &styles, id("b")).unwrap();
    assert_eq!([extent.width, extent.height], [30, 260]);
    for (offsets, y) in [(BTreeMap::new(), 75.0), (offsets, 45.0)] {
        assert_eq!(
            hit::elements_at_point(&snap, &styles, &offsets, [60.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(!hit::elements_at_point(&snap, &styles, &offsets, [72.0, y])
            .unwrap()
            .contains(&id("f")));
    }
    let sibling = id("a");
    let original = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(scroll::scroll_translation(&snap, &styles, id("w"), &BTreeMap::new()).is_ok());
    assert!(hit::elements_at_point(&snap, &styles, &BTreeMap::new(), [60.0, 75.0]).is_err());
    styles.get_mut(&sibling).unwrap().style = original;
    styles.remove(&sibling);
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
}

#[test]
fn multi_flex_gap_items_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-gap-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-gap-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap();
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let rect = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["count"]
                );
            }
        }
    }
}

#[test]
fn host_evidence_gap_multi_flex_matches_chrome_and_checks_siblings() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-gap-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-gap-chrome-control.mjs"
            ))
        )
    );
    let tree=Tree::parse("<body style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=p style='display:flex;width:100px;column-gap:10px;height:80px'><div id=a style='width:80px;height:80px'></div><div id=b style='width:40px;height:80px;overflow:hidden;transform:translate(1px,0px)'><div id=f style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div><div id=q style='position:absolute;left:5px;top:7px;width:20px;height:10px'></div><div id=z style='position:fixed;left:0;top:250px;width:5px;height:10px'></div></div></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    assert!(snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default()
    )
    .is_err());
    for mode in ["missing", "foreign", "duplicate", "duplicate-path"] {
        let mut bad = captured.clone();
        let index = bad
            .identities
            .iter()
            .position(|v| v.id == source_id(DOCUMENT, tree.get_element_by_id("a").unwrap()))
            .unwrap();
        match mode {
            "missing" => {
                bad.identities.remove(index);
            }
            "foreign" => {
                bad.identities[index].id =
                    source_id(DOCUMENT + 1, tree.get_element_by_id("a").unwrap());
            }
            "duplicate-path" => bad.identities[index].path = bad.identities[0].path.clone(),
            _ => bad.identities[index].id = bad.identities[0].id,
        }
        assert!(
            snapshot_with_stacking_contexts_no_generated_content(
                &style,
                &bad,
                &LiveOptions { layout_scale: 1.0 },
                &[],
                |_| Ok(()),
                &inputs,
                &mut Diagnostics::default()
            )
            .is_err(),
            "{mode}"
        );
    }
    let flex = tree.get_element_by_id("p").unwrap();
    let changed = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| {
            fn swap(nodes: &mut [StyledNode], owner: Handle) {
                for node in nodes {
                    if let StyledNode::Element(element) = node {
                        if element.source == Some(owner) {
                            element.children.swap(0, 1);
                        }
                        swap(&mut element.children, owner);
                    }
                }
            }
            swap(nodes, flex);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(changed.is_err());
    let (snap, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("b"), [0.0, 10.0])]);
    for (index, name) in ["p", "a", "b", "f", "q"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snap, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snap, &styles, source, &offsets).unwrap();
        for (key, actual) in [
            ("initial", [rect.x, rect.y, rect.width, rect.height]),
            (
                "scrolled",
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
            ),
        ] {
            let expected: Vec<f32> = oracle[key]["rects"][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    let extent = scroll::scroll_metrics(&snap, &styles, id("b")).unwrap();
    assert_eq!([extent.width, extent.height], [30, 260]);
    for (offsets, y) in [(BTreeMap::new(), 75.0), (offsets, 45.0)] {
        assert_eq!(
            hit::elements_at_point(&snap, &styles, &offsets, [130.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snap, &styles, &offsets, [142.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    let sibling = id("a");
    let original = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(scroll::scroll_translation(&snap, &styles, id("w"), &BTreeMap::new()).is_ok());
    assert!(hit::elements_at_point(&snap, &styles, &BTreeMap::new(), [130.0, 75.0]).is_err());
    styles.get_mut(&sibling).unwrap().style = original;
    styles.remove(&sibling);
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
}

#[test]
fn multi_flex_zero_fractional_and_full_gap_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-gap-chrome158.json"
    ))
    .unwrap();
    for case in oracle["specialCases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let result = grid_snapshot_with_proof(html);
        let snap = result.unwrap_or_else(|e| panic!("{}: {e:?}", case["gap"]));
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let r = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [r.x, r.y, r.width, r.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["gap"]
                );
            }
        }
    }
}

#[test]
fn multi_flex_rejects_unproven_gaps() {
    for suffix in [
        "column-gap:-1px",
        "column-gap:1%",
        "column-gap:0.01px",
        "column-gap:101px",
        "column-gap:1000001px",
        "column-gap:1px\u{a0}",
        "column-gap:1px\u{b}",
        "--g:1px;column-gap:var(--g)",
        "gap:1px 2px 3px",
        "--g:1px;row-gap:var(--g)",
        "column-gap:2px;gap:4px\u{a0}",
    ] {
        let html=format!("<body style='margin:0'><div style='display:flex;width:100px;height:80px;{suffix}'><div style='width:60px;height:80px'></div><div style='width:60px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div></div></body>");
        assert!(grid_snapshot_with_proof(&html).is_err(), "{suffix}");
    }
}

#[test]
fn multi_flex_gap_reverse_items_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-gap-reverse-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-gap-reverse-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap();
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let rect = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["count"]
                );
            }
        }
    }
}

#[test]
fn host_evidence_gap_reverse_multi_flex_matches_chrome_and_checks_siblings() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-gap-reverse-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-gap-reverse-chrome-control.mjs"
            ))
        )
    );
    let tree=Tree::parse("<body style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=p style='display:flex;flex-direction:row-reverse;width:100px;column-gap:10px;height:80px'><div id=a style='width:80px;height:80px'></div><div id=b style='width:40px;height:80px;overflow:hidden;transform:translate(1px,0px)'><div id=f style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div><div id=q style='position:absolute;left:5px;top:7px;width:20px;height:10px'></div><div id=z style='position:fixed;left:0;top:250px;width:5px;height:10px'></div></div></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    assert!(snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default()
    )
    .is_err());
    for mode in ["missing", "foreign", "duplicate", "duplicate-path"] {
        let mut bad = captured.clone();
        let index = bad
            .identities
            .iter()
            .position(|v| v.id == source_id(DOCUMENT, tree.get_element_by_id("a").unwrap()))
            .unwrap();
        match mode {
            "missing" => {
                bad.identities.remove(index);
            }
            "foreign" => {
                bad.identities[index].id =
                    source_id(DOCUMENT + 1, tree.get_element_by_id("a").unwrap());
            }
            "duplicate-path" => bad.identities[index].path = bad.identities[0].path.clone(),
            _ => bad.identities[index].id = bad.identities[0].id,
        }
        assert!(
            snapshot_with_stacking_contexts_no_generated_content(
                &style,
                &bad,
                &LiveOptions { layout_scale: 1.0 },
                &[],
                |_| Ok(()),
                &inputs,
                &mut Diagnostics::default()
            )
            .is_err(),
            "{mode}"
        );
    }
    let flex = tree.get_element_by_id("p").unwrap();
    let changed = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| {
            fn swap(nodes: &mut [StyledNode], owner: Handle) {
                for node in nodes {
                    if let StyledNode::Element(element) = node {
                        if element.source == Some(owner) {
                            element.children.swap(0, 1);
                        }
                        swap(&mut element.children, owner);
                    }
                }
            }
            swap(nodes, flex);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(changed.is_err());
    let (snap, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("b"), [0.0, 10.0])]);
    for (index, name) in ["p", "a", "b", "f", "q"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snap, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snap, &styles, source, &offsets).unwrap();
        for (key, actual) in [
            ("initial", [rect.x, rect.y, rect.width, rect.height]),
            (
                "scrolled",
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
            ),
        ] {
            let expected: Vec<f32> = oracle[key]["rects"][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    let extent = scroll::scroll_metrics(&snap, &styles, id("b")).unwrap();
    assert_eq!([extent.width, extent.height], [30, 260]);
    for (offsets, y) in [(BTreeMap::new(), 75.0), (offsets, 45.0)] {
        assert_eq!(
            hit::elements_at_point(&snap, &styles, &offsets, [60.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(!hit::elements_at_point(&snap, &styles, &offsets, [72.0, y])
            .unwrap()
            .contains(&id("f")));
    }
    let sibling = id("a");
    let original = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(scroll::scroll_translation(&snap, &styles, id("w"), &BTreeMap::new()).is_ok());
    assert!(hit::elements_at_point(&snap, &styles, &BTreeMap::new(), [60.0, 75.0]).is_err());
    styles.get_mut(&sibling).unwrap().style = original;
    styles.remove(&sibling);
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
}

#[test]
fn multi_flex_center_items_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-center-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-center-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap();
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let rect = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["count"]
                );
            }
        }
    }
}

#[test]
fn host_evidence_center_multi_flex_matches_chrome_and_checks_siblings() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-center-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-center-chrome-control.mjs"
            ))
        )
    );
    let tree=Tree::parse("<body style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=p style='display:flex;justify-content:center;align-items:center;width:100px;column-gap:10px;height:120px'><div id=a style='width:80px;height:80px'></div><div id=b style='width:40px;height:80px;overflow:hidden;transform:translate(1px,0px)'><div id=f style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div><div id=q style='position:absolute;left:5px;top:7px;width:20px;height:10px'></div><div id=z style='position:fixed;left:0;top:250px;width:5px;height:10px'></div></div></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    assert!(snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default()
    )
    .is_err());
    for mode in ["missing", "foreign", "duplicate", "duplicate-path"] {
        let mut bad = captured.clone();
        let index = bad
            .identities
            .iter()
            .position(|v| v.id == source_id(DOCUMENT, tree.get_element_by_id("a").unwrap()))
            .unwrap();
        match mode {
            "missing" => {
                bad.identities.remove(index);
            }
            "foreign" => {
                bad.identities[index].id =
                    source_id(DOCUMENT + 1, tree.get_element_by_id("a").unwrap());
            }
            "duplicate-path" => bad.identities[index].path = bad.identities[0].path.clone(),
            _ => bad.identities[index].id = bad.identities[0].id,
        }
        assert!(
            snapshot_with_stacking_contexts_no_generated_content(
                &style,
                &bad,
                &LiveOptions { layout_scale: 1.0 },
                &[],
                |_| Ok(()),
                &inputs,
                &mut Diagnostics::default()
            )
            .is_err(),
            "{mode}"
        );
    }
    let flex = tree.get_element_by_id("p").unwrap();
    let changed = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| {
            fn swap(nodes: &mut [StyledNode], owner: Handle) {
                for node in nodes {
                    if let StyledNode::Element(element) = node {
                        if element.source == Some(owner) {
                            element.children.swap(0, 1);
                        }
                        swap(&mut element.children, owner);
                    }
                }
            }
            swap(nodes, flex);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(changed.is_err());
    let (snap, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("b"), [0.0, 10.0])]);
    for (index, name) in ["p", "a", "b", "f", "q"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snap, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snap, &styles, source, &offsets).unwrap();
        for (key, actual) in [
            ("initial", [rect.x, rect.y, rect.width, rect.height]),
            (
                "scrolled",
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
            ),
        ] {
            let expected: Vec<f32> = oracle[key]["rects"][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    let extent = scroll::scroll_metrics(&snap, &styles, id("b")).unwrap();
    assert_eq!([extent.width, extent.height], [30, 260]);
    for (offsets, y) in [(BTreeMap::new(), 95.0), (offsets, 65.0)] {
        assert_eq!(
            hit::elements_at_point(&snap, &styles, &offsets, [130.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snap, &styles, &offsets, [142.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    let sibling = id("a");
    let original = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(scroll::scroll_translation(&snap, &styles, id("w"), &BTreeMap::new()).is_ok());
    assert!(hit::elements_at_point(&snap, &styles, &BTreeMap::new(), [130.0, 95.0]).is_err());
    styles.get_mut(&sibling).unwrap().style = original;
    styles.remove(&sibling);
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
}

#[test]
fn multi_flex_center_reverse_items_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-center-reverse-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-center-reverse-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap();
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let rect = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["count"]
                );
            }
        }
    }
}

#[test]
fn host_evidence_center_reverse_multi_flex_matches_chrome_and_checks_siblings() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-center-reverse-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-center-reverse-chrome-control.mjs"
            ))
        )
    );
    let tree=Tree::parse("<body style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=p style='display:flex;flex-direction:row-reverse;justify-content:center;align-items:center;width:100px;column-gap:10px;height:120px'><div id=a style='width:80px;height:80px'></div><div id=b style='width:40px;height:80px;overflow:hidden;transform:translate(1px,0px)'><div id=f style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div><div id=q style='position:absolute;left:5px;top:7px;width:20px;height:10px'></div><div id=z style='position:fixed;left:0;top:250px;width:5px;height:10px'></div></div></div></div></body>");
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    assert!(snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default()
    )
    .is_err());
    for mode in ["missing", "foreign", "duplicate", "duplicate-path"] {
        let mut bad = captured.clone();
        let index = bad
            .identities
            .iter()
            .position(|v| v.id == source_id(DOCUMENT, tree.get_element_by_id("a").unwrap()))
            .unwrap();
        match mode {
            "missing" => {
                bad.identities.remove(index);
            }
            "foreign" => {
                bad.identities[index].id =
                    source_id(DOCUMENT + 1, tree.get_element_by_id("a").unwrap());
            }
            "duplicate-path" => bad.identities[index].path = bad.identities[0].path.clone(),
            _ => bad.identities[index].id = bad.identities[0].id,
        }
        assert!(
            snapshot_with_stacking_contexts_no_generated_content(
                &style,
                &bad,
                &LiveOptions { layout_scale: 1.0 },
                &[],
                |_| Ok(()),
                &inputs,
                &mut Diagnostics::default()
            )
            .is_err(),
            "{mode}"
        );
    }
    let flex = tree.get_element_by_id("p").unwrap();
    let changed = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| {
            fn swap(nodes: &mut [StyledNode], owner: Handle) {
                for node in nodes {
                    if let StyledNode::Element(element) = node {
                        if element.source == Some(owner) {
                            element.children.swap(0, 1);
                        }
                        swap(&mut element.children, owner);
                    }
                }
            }
            swap(nodes, flex);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    );
    assert!(changed.is_err());
    let (snap, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("b"), [0.0, 10.0])]);
    for (index, name) in ["p", "a", "b", "f", "q"].into_iter().enumerate() {
        let source = id(name);
        let rect = metrics::element_geometry(&snap, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snap, &styles, source, &offsets).unwrap();
        for (key, actual) in [
            ("initial", [rect.x, rect.y, rect.width, rect.height]),
            (
                "scrolled",
                [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ],
            ),
        ] {
            let expected: Vec<f32> = oracle[key]["rects"][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    let extent = scroll::scroll_metrics(&snap, &styles, id("b")).unwrap();
    assert_eq!([extent.width, extent.height], [30, 260]);
    for (offsets, y) in [(BTreeMap::new(), 95.0), (offsets, 65.0)] {
        assert_eq!(
            hit::elements_at_point(&snap, &styles, &offsets, [60.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(!hit::elements_at_point(&snap, &styles, &offsets, [72.0, y])
            .unwrap()
            .contains(&id("f")));
    }
    let sibling = id("a");
    let original = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(scroll::scroll_translation(&snap, &styles, id("w"), &BTreeMap::new()).is_ok());
    assert!(hit::elements_at_point(&snap, &styles, &BTreeMap::new(), [60.0, 95.0]).is_err());
    styles.get_mut(&sibling).unwrap().style = original;
    styles.remove(&sibling);
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
}

#[test]
fn centered_multi_flex_rejects_unaligned_offsets() {
    for suffix in [
        "justify-content:center;width:120.015625px",
        "align-items:center;height:80.015625px",
        "justify-content:CENTER",
        "align-items:CENTER",
        "--x:center;justify-content:var(--x)",
        "--x:center;align-items:var(--x)",
    ] {
        let html=format!("<body style='margin:0'><div style='display:flex;width:120px;height:80px;{suffix}'><div style='width:40px;height:80px'></div><div style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div></div></body>");
        assert!(grid_snapshot_with_proof(&html).is_err(), "{suffix}");
    }
}

#[test]
fn ancestor_gap_does_not_invalidate_unrelated_no_gap_flex() {
    let html="<body style='margin:0'><div style='gap:5px'><div style='display:flex;width:100px;height:80px'><div style='width:60px;height:80px'></div><div style='width:60px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:20%;height:50%'></div></div></div></div></body>";
    assert!(grid_snapshot_with_proof(html).is_ok());
}

#[test]
fn multi_flex_alignment_modes_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-align-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-align-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap();
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let rect = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["count"]
                );
            }
        }
    }
}

#[test]
fn multi_flex_alignment_rejects_unproven_distribution() {
    for suffix in [
        "justify-content:space-evenly;width:120px",
        "justify-content:space-between;width:120.01px",
        "justify-content:space-around;width:120.015625px",
        "justify-content:space-evenly;width:120.015625px",
        "justify-content:start;flex-direction:row-reverse",
        "justify-content:end;flex-direction:row-reverse",
        "justify-content:baseline",
        "align-items:baseline",
    ] {
        let html=format!("<body style='margin:0'><div style='display:flex;width:120px;height:80px;{suffix}'><div style='width:40px;height:80px'></div><div style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div></div></body>");
        assert!(grid_snapshot_with_proof(&html).is_err(), "{suffix}");
    }
}

#[test]
fn distributed_flex_alignment_scroll_hit_and_clip_match_chrome() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-align-chrome158.json"
    ))
    .unwrap();
    let case = &oracle["hitCase"];
    let tree = Tree::parse(case["markup"].as_str().unwrap());
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let (snap, styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("b"), [0.0, 10.0])]);
    for (index, name) in ["b", "f", "q"].into_iter().enumerate() {
        let source = id(name);
        let r = metrics::element_geometry(&snap, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snap, &styles, source, &offsets).unwrap();
        for (key, actual) in [
            ("initial", [r.x, r.y, r.width, r.height]),
            (
                "scrolled",
                [r.x - shift[0], r.y - shift[1], r.width, r.height],
            ),
        ] {
            let expected: Vec<f32> = case[key]["rects"][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 115.0), (offsets, 85.0)] {
        assert_eq!(
            hit::elements_at_point(&snap, &styles, &offsets, [177.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snap, &styles, &offsets, [195.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
}

#[test]
fn multi_flex_order_evidence_rejects_reordered_fresh_styles() {
    use crate::cssom_view::{hit, scroll};
    use std::collections::BTreeMap;
    fn capture_with_children(
        tree: &Tree,
        children: &HashMap<Handle, Vec<Handle>>,
    ) -> (
        crate::layout_snapshot::LayoutSnapshot,
        crate::cssom_view::scroll::SourceStyles,
    ) {
        let captured = capture_light(tree, children);
        let matched = super::testing::prematch(tree, "", 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: live(tree, &provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        assert!(snapshot(
            &style,
            &captured,
            &LiveOptions { layout_scale: 1.0 },
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
        let altered = snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &captured,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |nodes| {
                fn clear(nodes: &mut [StyledNode], target: Handle) {
                    for node in nodes {
                        if let StyledNode::Element(element) = node {
                            if element.source == Some(target) {
                                element.style.clear_native_source_order();
                            }
                            clear(&mut element.children, target);
                        }
                    }
                }
                clear(nodes, tree.get_element_by_id("a").unwrap());
                Ok(())
            },
            &inputs,
            &mut Diagnostics::default(),
        );
        assert!(altered.is_err());
        snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &captured,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |nodes| Ok(super::testing::collect(nodes)),
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap()
    }
    let tree=Tree::parse("<!doctype html><body style='margin:0'><div id=w style='position:absolute;left:40px;top:30px'><div id=g style='display:flex;width:120px;height:80px'><div id=a style='width:60px;height:80px'></div><div id=b style='width:60px;height:80px'></div><div id=p style='width:60px;height:80px;overflow:hidden;transform:translate(1px,0)'><div id=f style='position:fixed;left:5px;top:7px;width:20px;height:10px'></div></div></div></div></body>");
    let children = light_children(&tree);
    let (snapshot, mut styles) = capture_with_children(&tree, &children);
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let fixed = id("f");
    assert!(scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_ok());
    let mut reordered = children.clone();
    reordered
        .get_mut(&tree.get_element_by_id("g").unwrap())
        .unwrap()
        .swap(0, 1);
    let (_, fresh_styles) = capture_with_children(&tree, &reordered);
    assert!(scroll::scroll_translation(&snapshot, &fresh_styles, fixed, &BTreeMap::new()).is_err());
    assert!(
        hit::elements_at_point(&snapshot, &fresh_styles, &BTreeMap::new(), [80.0, 50.0]).is_err()
    );
    let mut moved = children.clone();
    moved
        .get_mut(&tree.get_element_by_id("g").unwrap())
        .unwrap()
        .swap(0, 2);
    let (moved_snapshot, moved_styles) = capture_with_children(&tree, &moved);
    assert_ne!(
        crate::cssom_view::metrics::element_geometry(&snapshot, fixed)
            .unwrap()
            .bounds,
        crate::cssom_view::metrics::element_geometry(&moved_snapshot, fixed)
            .unwrap()
            .bounds
    );
    assert!(scroll::scroll_translation(&snapshot, &moved_styles, fixed, &BTreeMap::new()).is_err());
    assert!(
        hit::elements_at_point(&snapshot, &moved_styles, &BTreeMap::new(), [80.0, 50.0]).is_err()
    );
    let original = styles.get(&id("a")).unwrap().style.clone();
    let sibling = styles.get(&id("b")).unwrap().style.clone();
    styles.get_mut(&id("a")).unwrap().style = sibling;
    assert!(scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_err());
    styles.get_mut(&id("a")).unwrap().style = original.clone();
    styles
        .get_mut(&id("a"))
        .unwrap()
        .style
        .clear_native_source_order();
    assert!(scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_err());
    styles.get_mut(&id("a")).unwrap().style = original.clone();
    let path = original.native_source_order().unwrap().1.to_vec();
    styles
        .get_mut(&id("a"))
        .unwrap()
        .style
        .set_native_source_order(
            source_id(DOCUMENT + 1, tree.get_element_by_id("a").unwrap()).0,
            &path,
        );
    assert!(scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_err());
    styles.get_mut(&id("a")).unwrap().style = original;
    styles.get_mut(&id("a")).unwrap().parent = None;
    assert!(scroll::scroll_translation(&snapshot, &styles, fixed, &BTreeMap::new()).is_err());
}

#[test]
fn multi_flex_content_sibling_probe() {
    let html="<body style='margin:0'><div style='display:flex;width:160px;height:80px'><div style='width:80px;height:80px'><div style='width:100px;height:20px'></div></div><div style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div></div></body>";
    assert!(grid_snapshot_with_proof(html).is_ok());
}

#[test]
fn multi_flex_content_siblings_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-content-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-flex-content-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap();
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let rect = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [rect.x, rect.y, rect.width, rect.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{} {name}: {got} vs {want}",
                    case["count"]
                );
            }
        }
    }
}

#[test]
fn multi_flex_content_overlap_scroll_hit_and_clip_match_chrome() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-content-chrome158.json"
    ))
    .unwrap();
    let case = &oracle["hitCase"];
    let tree = Tree::parse(case["markup"].as_str().unwrap());
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let (snap, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    let offsets = BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0]), (id("b"), [0.0, 10.0])]);
    for (index, name) in ["a", "leaf", "b", "f", "q"].into_iter().enumerate() {
        let source = id(name);
        let r = metrics::element_geometry(&snap, source).unwrap().bounds;
        let shift = scroll::scroll_translation(&snap, &styles, source, &offsets).unwrap();
        for (key, actual) in [
            ("initial", [r.x, r.y, r.width, r.height]),
            (
                "scrolled",
                [r.x - shift[0], r.y - shift[1], r.width, r.height],
            ),
        ] {
            let expected: Vec<f32> = case[key]["rects"][index]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(actual.as_slice(), expected, "{name} {key}");
        }
    }
    for (offsets, y) in [(BTreeMap::new(), 75.0), (offsets, 45.0)] {
        assert_eq!(
            hit::elements_at_point(&snap, &styles, &offsets, [155.0, y])
                .unwrap()
                .first(),
            Some(&id("f"))
        );
        assert!(
            !hit::elements_at_point(&snap, &styles, &offsets, [175.0, y])
                .unwrap()
                .contains(&id("f"))
        );
    }
    let leaf = id("leaf");
    styles.get_mut(&leaf).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(hit::elements_at_point(&snap, &styles, &BTreeMap::new(), [155.0, 75.0]).is_err());
}

#[test]
fn multi_flex_content_sibling_rejects_unproven_profiles() {
    let check = |parent: &str, content: &str| {
        let html=format!("<body style='margin:0'><div style='display:flex;width:{parent};height:80px'><div style='width:80px;height:80px'>{content}</div><div style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div></div></body>");
        assert!(
            grid_snapshot_with_proof(&html).is_err(),
            "{parent} / {content}"
        );
    };
    check("100px", "<div style='width:20px;height:20px'></div>");
    for content in [
        "text",
        "<span style='width:20px;height:20px'></span>",
        "<img style='width:20px;height:20px'>",
        "<div style='width:20px;height:20px'><div></div></div>",
        "<div style='width:20%;height:20px'></div>",
        "<div style='width:20px;height:auto'></div>",
        "<div style='width:20px;height:20px;position:relative'></div>",
        "<div style='width:20px;height:20px;float:left'></div>",
        "<div style='width:20px;height:20px;margin:1px'></div>",
        "<div style='width:20px;height:20px;overflow:auto'></div>",
        "<div style='width:20px;height:20px;transform:translate(1px,0)'></div>",
        "<div style='--x:20px;width:var(--x);height:20px'></div>",
    ] {
        check("160px", content);
    }
}

#[test]
fn multi_flex_content_sibling_overflow_matches_chrome() {
    use crate::cssom_view::{hit, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-flex-content-chrome158.json"
    ))
    .unwrap();
    for case in oracle["siblingCases"].as_array().unwrap() {
        let tree = Tree::parse(case["markup"].as_str().unwrap());
        let children = light_children(&tree);
        let captured = capture_light(&tree, &children);
        let matched = super::testing::prematch(&tree, "", 200.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: live(&tree, &provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = SnapshotInputs {
            width: 200.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let (snap, styles) = snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &captured,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |nodes| Ok(super::testing::collect(nodes)),
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap();
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        let extent = scroll::scroll_metrics(&snap, &styles, id("a")).unwrap();
        assert_eq!(
            [extent.width, extent.height],
            [
                case["extent"][0].as_i64().unwrap() as i32,
                case["extent"][1].as_i64().unwrap() as i32
            ]
        );
        let hits = hit::elements_at_point(&snap, &styles, &BTreeMap::new(), [125.0, 35.0]).unwrap();
        assert_eq!(
            hits.first() == Some(&id("leaf")),
            case["hit"] == "leaf",
            "{}",
            case["overflow"]
        );
    }
}

#[test]
fn host_evidence_flex_wrap_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-wrap-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-wrap-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 20);
    for case in oracle["cases"].as_array().unwrap() {
        host_evidence_flex_wrap_matches_chrome_case(case);
    }
}

fn host_evidence_flex_wrap_matches_chrome_case(case: &serde_json::Value) {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let count = case["count"].as_u64().unwrap() as usize;
    let owner = case["owner"].as_u64().unwrap() as usize;
    let items:String=(0..count).map(|i|if i==owner {format!("<div id=p style='width:60px;height:60px;overflow:hidden;transform:translate(1px,0)'><div id=f style='position:fixed;left:{};top:{};width:20px;height:10px'></div></div>",case["left"].as_str().unwrap(),case["top"].as_str().unwrap())}else{format!("<div id=s{i} style='width:60px;height:60px'></div>")}).collect();
    let html=format!("<!doctype html><body id=u style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=g style='display:flex;flex-wrap:wrap;width:100px;height:{}px;align-content:flex-start'>{items}</div></div></body>",count*60);
    let tree = Tree::parse(&html);
    let children = light_children(&tree);
    let capture = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 240.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 240.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    if flex_wrap_guard_case(count, owner, case) {
        assert!(snapshot(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
        let mut duplicate = capture.clone();
        duplicate.identities.push(duplicate.identities[0].clone());
        assert!(snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &duplicate,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
    }
    let (snapshot, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap_or_else(|e| panic!("{case}: {e:?}"));
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    for (i, name) in ["g", "p", "f", "u"].into_iter().enumerate() {
        let rect = metrics::element_geometry(&snapshot, id(name))
            .unwrap()
            .bounds;
        for (key, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            let shift = scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
            for (a, b) in [
                rect.x - shift[0],
                rect.y - shift[1],
                rect.width,
                rect.height,
            ]
            .into_iter()
            .zip(case[key][i].as_array().unwrap())
            {
                assert!(
                    (f64::from(a) - b.as_f64().unwrap()).abs() < 0.001,
                    "{name} {key}: {case}"
                );
            }
        }
    }
    let r = case["initial"][2].as_array().unwrap();
    let point = [
        r[0].as_f64().unwrap() + r[2].as_f64().unwrap() / 2.0,
        r[1].as_f64().unwrap() + r[3].as_f64().unwrap() / 2.0,
    ];
    let hits = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).unwrap();
    assert_eq!(hits.first() == Some(&id("f")), case["hit"] == "f", "{case}");
    if flex_wrap_guard_case(count, owner, case) {
        let mut reordered = children.clone();
        reordered
            .get_mut(&tree.get_element_by_id("g").unwrap())
            .unwrap()
            .swap(0, 1);
        let fresh_capture = capture_light(&tree, &reordered);
        let fresh_provider = |h: Handle| reordered.get(&h).map_or(&[][..], Vec::as_slice);
        let fresh_style = LiveStyle {
            tree: live(&tree, &fresh_provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        let (fresh_snapshot, fresh_styles) = snapshot_with_stacking_contexts_no_generated_content(
            &fresh_style,
            &fresh_capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |nodes| Ok(super::testing::collect(nodes)),
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap();
        assert_ne!(
            metrics::element_geometry(&snapshot, id("f"))
                .unwrap()
                .bounds,
            metrics::element_geometry(&fresh_snapshot, id("f"))
                .unwrap()
                .bounds
        );
        assert!(
            scroll::scroll_translation(&snapshot, &fresh_styles, id("f"), &BTreeMap::new())
                .is_err()
        );
        assert!(hit::elements_at_point(&snapshot, &fresh_styles, &BTreeMap::new(), point).is_err());
    }
    let sibling_name = format!("s{}", i32::from(owner == 0));
    let sibling = id(&sibling_name);
    let old = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snapshot, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).is_err());
    styles.get_mut(&sibling).unwrap().style = old;
}

#[test]
fn flex_wrap_rejects_unproven_profiles() {
    let check = |parent: &str, first: &str, owner: &str, fixed: &str| {
        let html=format!("<!doctype html><body style='margin:0'><div style='{parent}'><div style='{first}'></div><div style='{owner}'><div style='{fixed}'></div></div></div></body>");
        assert!(
            grid_snapshot_with_proof(&html).is_err(),
            "{parent} / {first} / {owner} / {fixed}"
        );
    };
    let parent = "display:flex;flex-wrap:wrap;width:100px;height:120px;align-content:flex-start";
    let first = "width:60px;height:60px";
    let owner = "width:60px;height:60px;overflow:hidden;transform:translate(1px,0)";
    let fixed = "position:fixed;left:5px;top:7px;width:20px;height:10px";
    for suffix in [
        "flex-wrap:wrap-reverse;align-content:start",
        "height:140.1px",
        "align-content:baseline",
        "align-items:baseline",
        "justify-content:safe center",
        "row-gap:1px",
        "column-gap:1%",
        "flex-direction:column",
    ] {
        check(&format!("{parent};{suffix}"), first, owner, fixed);
    }
    for suffix in [
        "width:40.1px",
        "height:60.5px",
        "height:50.1px",
        "flex:var(--missing,1)",
        "margin:1px",
    ] {
        check(parent, &format!("{first};{suffix}"), owner, fixed);
    }
    for suffix in ["height:auto", "transform:rotate(10deg)", "width:50.1px"] {
        check(parent, first, &format!("{owner};{suffix}"), fixed);
    }
    check(parent, first, owner, &format!("{fixed};top:33.333%"));
}

#[test]
fn host_evidence_multi_grid_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-multi-grid-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-multi-grid-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 18);
    for case in oracle["cases"].as_array().unwrap() {
        host_evidence_multi_grid_matches_chrome_case(case);
    }
}

fn host_evidence_multi_grid_matches_chrome_case(case: &serde_json::Value) {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let tracks = case["tracks"].as_array().unwrap();
    let widths = [tracks[0].as_u64().unwrap(), tracks[1].as_u64().unwrap()];
    let owner = case["ownerIndex"].as_u64().unwrap() as usize;
    let items: String = widths.iter().enumerate().map(|(i,w)| if i==owner {format!("<div id=p style='width:{w}px;height:80px;overflow:hidden;transform:translate(1px,0)'><div id=f style='position:fixed;left:{};top:7px;width:20px;height:10px'></div></div>",case["left"].as_str().unwrap())} else {format!("<div id=s style='width:{w}px;height:80px'></div>")}).collect();
    let html=format!("<!doctype html><body id=u style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=g style='display:grid;width:{}px;grid-template-columns:{}px {}px'>{items}</div></div></body>",widths[0]+widths[1],widths[0],widths[1]);
    let tree = Tree::parse(&html);
    let children = light_children(&tree);
    let capture = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 240.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 240.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    if grid_guard_case(widths, owner, case) {
        assert!(snapshot(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
        let mut duplicate = capture.clone();
        duplicate.identities.push(duplicate.identities[0].clone());
        assert!(snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &duplicate,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
        let altered = snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |nodes| {
                fn alter(nodes: &mut [StyledNode], target: Handle) {
                    for node in nodes {
                        if let StyledNode::Element(element) = node {
                            if element.source == Some(target) {
                                element.style =
                                    crate::ComputedStyle::from_pairs(element.style.iter());
                            }
                            alter(&mut element.children, target);
                        }
                    }
                }
                alter(nodes, tree.get_element_by_id("s").unwrap());
                Ok(())
            },
            &inputs,
            &mut Diagnostics::default(),
        );
        assert!(altered.is_err());
    }
    let (snapshot, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap_or_else(|e| panic!("{case}: {e:?}"));
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    for (i, name) in ["g", "p", "s", "f", "u"].into_iter().enumerate() {
        let rect = metrics::element_geometry(&snapshot, id(name))
            .unwrap()
            .bounds;
        for (key, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            let shift = scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
            let got = [
                rect.x - shift[0],
                rect.y - shift[1],
                rect.width,
                rect.height,
            ];
            let want = case[key][i].as_array().unwrap();
            for (a, b) in got.into_iter().zip(want) {
                assert!(
                    (f64::from(a) - b.as_f64().unwrap()).abs() < 0.001,
                    "{name} {key}: {case}"
                );
            }
        }
    }
    let r = case["initial"][3].as_array().unwrap();
    let point = [
        r[0].as_f64().unwrap() + r[2].as_f64().unwrap() / 2.0,
        r[1].as_f64().unwrap() + r[3].as_f64().unwrap() / 2.0,
    ];
    let hits = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).unwrap();
    assert_eq!(hits.first() == Some(&id("f")), case["hit"] == "f", "{case}");
    if grid_guard_case(widths, owner, case) {
        let mut reordered = children.clone();
        reordered
            .get_mut(&tree.get_element_by_id("g").unwrap())
            .unwrap()
            .swap(0, 1);
        let fresh_capture = capture_light(&tree, &reordered);
        let fresh_provider = |h: Handle| reordered.get(&h).map_or(&[][..], Vec::as_slice);
        let fresh_style = LiveStyle {
            tree: live(&tree, &fresh_provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        let (fresh_snapshot, fresh_styles) = snapshot_with_stacking_contexts_no_generated_content(
            &fresh_style,
            &fresh_capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |nodes| Ok(super::testing::collect(nodes)),
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap();
        assert_ne!(
            metrics::element_geometry(&snapshot, id("f"))
                .unwrap()
                .bounds,
            metrics::element_geometry(&fresh_snapshot, id("f"))
                .unwrap()
                .bounds
        );
        assert!(
            scroll::scroll_translation(&snapshot, &fresh_styles, id("f"), &BTreeMap::new())
                .is_err()
        );
        assert!(hit::elements_at_point(&snapshot, &fresh_styles, &BTreeMap::new(), point).is_err());
    }
    let sibling = id("s");
    let old = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snapshot, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).is_err());
    styles.get_mut(&sibling).unwrap().style = old;
}

#[test]
fn multi_grid_rejects_unproven_profiles() {
    let check = |parent: &str, sibling: &str, owner: &str, fixed: &str| {
        let html=format!("<!doctype html><body style='margin:0'><div style='{parent}'><div style='{sibling}'></div><div style='{owner}'><div style='{fixed}'></div></div></div></body>");
        assert!(
            grid_snapshot_with_proof(&html).is_err(),
            "{parent} / {sibling} / {owner} / {fixed}"
        );
    };
    let parent = "display:grid;width:100px;grid-template-columns:50px 50px";
    let sibling = "width:50px;height:80px";
    let owner = "width:50px;height:80px;overflow:hidden;transform:translate(1px,0)";
    let fixed = "position:fixed;left:5px;top:7px;width:20px;height:10px";
    for suffix in [
        "gap:1%",
        "grid-template-columns:40px 50px",
        "grid-template-columns:50.5px 49.5px",
        "grid-template-columns:33px 33px 34px",
        "direction:rtl",
        "grid-auto-flow:column",
    ] {
        check(&format!("{parent};{suffix}"), sibling, owner, fixed);
    }
    for suffix in ["grid-column:2", "margin:1px"] {
        check(parent, &format!("{sibling};{suffix}"), owner, fixed);
    }
    for suffix in ["transform:rotate(10deg)", "grid-column:2", "width:40px"] {
        check(parent, sibling, &format!("{owner};{suffix}"), fixed);
    }
    check(parent, sibling, owner, &format!("{fixed};left:33.333%"));
}

#[test]
fn multi_flex_content_shrink_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-shrink-content-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-shrink-content-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap_or_else(|e| panic!("{case:?}: {e:?}"));
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let r = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [r.x, r.y, r.width, r.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{case:?} {name}: {got} vs {want}"
                );
            }
        }
    }
}

#[test]
fn multi_flex_content_shrink_rejects_larger_automatic_minimum() {
    let html = "<body style='margin:0'><div style='display:flex;width:60px;height:80px'><div style='width:40px;height:80px'><div style='width:1000001px;height:20px'></div></div><div style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div></div></body>";
    assert!(grid_snapshot_with_proof(html).is_err());
    for value in ["1px", "auto", "min-content", "var(--x)", "0px\u{a0}"] {
        let with_min = html.replace(
            "width:40px;height:80px'><div style='width:1000001px",
            &format!("width:40px;height:80px;--x:0;min-width:{value}'><div style='width:1000001px"),
        );
        assert!(grid_snapshot_with_proof(&with_min).is_err(), "{value}");
    }
}

#[test]
fn host_evidence_grid_content_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-grid-content-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-grid-content-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 24);
    for case in oracle["cases"].as_array().unwrap() {
        host_evidence_grid_content_matches_chrome_case(case);
    }
}

fn host_evidence_grid_content_matches_chrome_case(case: &serde_json::Value) {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let tracks = case["tracks"].as_array().unwrap();
    let widths = [tracks[0].as_u64().unwrap(), tracks[1].as_u64().unwrap()];
    let owner = case["ownerIndex"].as_u64().unwrap() as usize;
    let items: String = widths.iter().enumerate().map(|(i,w)| if i==owner {format!("<div id=p style='width:{w}px;height:80px;overflow:hidden;transform:translate(1px,0)'><div id=f style='position:fixed;left:{};top:7px;width:20px;height:10px'></div></div>",case["left"].as_str().unwrap())} else {format!("<div id=s style='width:{w}px;height:80px'><div id=l style='width:20px;height:{}px'></div></div>",case["leafHeight"].as_u64().unwrap())}).collect();
    let html=format!("<!doctype html><body id=u style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=g style='display:grid;width:{}px;grid-template-columns:{}px {}px'>{items}</div></div></body>",widths[0]+widths[1],widths[0],widths[1]);
    let tree = Tree::parse(&html);
    let children = light_children(&tree);
    let capture = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 240.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 240.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    if grid_guard_case(widths, owner, case) {
        assert!(snapshot(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
        let mut duplicate = capture.clone();
        duplicate.identities.push(duplicate.identities[0].clone());
        assert!(snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &duplicate,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
        let altered = snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |nodes| {
                fn alter(nodes: &mut [StyledNode], target: Handle) {
                    for node in nodes {
                        if let StyledNode::Element(element) = node {
                            if element.source == Some(target) {
                                element.style =
                                    crate::ComputedStyle::from_pairs(element.style.iter());
                            }
                            alter(&mut element.children, target);
                        }
                    }
                }
                alter(nodes, tree.get_element_by_id("s").unwrap());
                Ok(())
            },
            &inputs,
            &mut Diagnostics::default(),
        );
        assert!(altered.is_err());
    }
    let (snapshot, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap_or_else(|e| panic!("{case}: {e:?}"));
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    for (i, name) in ["g", "p", "s", "l", "f", "u"].into_iter().enumerate() {
        let rect = metrics::element_geometry(&snapshot, id(name))
            .unwrap()
            .bounds;
        for (key, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            let shift = scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
            let got = [
                rect.x - shift[0],
                rect.y - shift[1],
                rect.width,
                rect.height,
            ];
            let want = case[key][i].as_array().unwrap();
            for (a, b) in got.into_iter().zip(want) {
                assert!(
                    (f64::from(a) - b.as_f64().unwrap()).abs() < 0.001,
                    "{name} {key}: {case}"
                );
            }
        }
    }
    let r = case["initial"][4].as_array().unwrap();
    let point = [
        r[0].as_f64().unwrap() + r[2].as_f64().unwrap() / 2.0,
        r[1].as_f64().unwrap() + r[3].as_f64().unwrap() / 2.0,
    ];
    let hits = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).unwrap();
    assert_eq!(hits.first() == Some(&id("f")), case["hit"] == "f", "{case}");
    if grid_guard_case(widths, owner, case) {
        let mut reordered = children.clone();
        reordered
            .get_mut(&tree.get_element_by_id("g").unwrap())
            .unwrap()
            .swap(0, 1);
        let fresh_capture = capture_light(&tree, &reordered);
        let fresh_provider = |h: Handle| reordered.get(&h).map_or(&[][..], Vec::as_slice);
        let fresh_style = LiveStyle {
            tree: live(&tree, &fresh_provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        let (fresh_snapshot, fresh_styles) = snapshot_with_stacking_contexts_no_generated_content(
            &fresh_style,
            &fresh_capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |nodes| Ok(super::testing::collect(nodes)),
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap();
        assert_ne!(
            metrics::element_geometry(&snapshot, id("f"))
                .unwrap()
                .bounds,
            metrics::element_geometry(&fresh_snapshot, id("f"))
                .unwrap()
                .bounds
        );
        assert!(
            scroll::scroll_translation(&snapshot, &fresh_styles, id("f"), &BTreeMap::new())
                .is_err()
        );
        assert!(hit::elements_at_point(&snapshot, &fresh_styles, &BTreeMap::new(), point).is_err());
    }
    let sibling = id("l");
    let old = styles.get(&sibling).unwrap().style.clone();
    styles.get_mut(&sibling).unwrap().style = crate::ComputedStyle::default();
    assert!(scroll::scroll_translation(&snapshot, &styles, id("f"), &BTreeMap::new()).is_err());
    assert!(hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).is_err());
    styles.get_mut(&sibling).unwrap().style = old;
}

#[test]
fn multi_grid_content_rejects_unproven_profiles() {
    let check = |leaf: &str, inner: &str| {
        let html=format!("<!doctype html><body style='margin:0'><div style='display:grid;width:100px;grid-template-columns:50px 50px'><div style='width:50px;height:80px'><div style='{leaf}'>{inner}</div></div><div style='width:50px;height:80px;overflow:hidden;transform:translate(1px,0)'><div style='position:fixed;left:5px;top:7px;width:20px;height:10px'></div></div></div></body>");
        assert!(grid_snapshot_with_proof(&html).is_err(), "{leaf} / {inner}");
    };
    for suffix in [
        "width:50%",
        "width:60px",
        "height:auto",
        "height:20.5px",
        "position:relative",
        "float:left",
        "transform:translate(1px,0)",
        "margin:1px",
        "grid-column:2",
        "overflow:hidden",
    ] {
        check(&format!("width:20px;height:20px;{suffix}"), "");
    }
    check("width:20px;height:20px", "text");
    check("width:20px;height:20px", "<div></div>");
}

#[test]
fn host_evidence_many_grid_tracks_matches_chrome() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-grid-many-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-grid-many-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 76);
    for case in oracle["cases"].as_array().unwrap() {
        let tracks = case["tracks"].as_array().unwrap();
        let widths: Vec<_> = tracks.iter().map(|w| w.as_u64().unwrap()).collect();
        let owner = case["ownerIndex"].as_u64().unwrap() as usize;
        let rows: Vec<_> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h.as_u64().unwrap())
            .collect();
        let item_widths: Vec<_> = (0..widths.len() * rows.len())
            .map(|i| widths[i % widths.len()])
            .collect();
        let items: String = item_widths.iter().enumerate().map(|(i,w)| {
            let h = rows[i/widths.len()];
            if i==owner || case["allOwners"] == true {
                let id = if i==owner { "p".to_owned() } else { format!("s{i}") };
                let fixed = if i==owner { "f".to_owned() } else { format!("f{i}") };
                format!("<div id={id} style='width:{w}px;height:{h}px;overflow:hidden;transform:translate(1px,0)'><div id={fixed} style='position:fixed;left:{};top:7px;width:20px;height:10px'></div></div>",case["left"].as_str().unwrap())
            } else { format!("<div id=s{i} style='width:{w}px;height:{h}px'></div>") }
        }).collect();
        let columns = widths
            .iter()
            .map(|w| format!("{w}px"))
            .collect::<Vec<_>>()
            .join(" ");
        let row_style = if rows.len() > 1 {
            format!(
                ";grid-template-rows:{};column-gap:{}px;row-gap:{}px",
                rows.iter()
                    .map(|h| format!("{h}px"))
                    .collect::<Vec<_>>()
                    .join(" "),
                case["columnGap"],
                case["rowGap"]
            )
        } else {
            String::new()
        };
        let width = widths.iter().sum::<u64>() as f64
            + case["columnGap"].as_f64().unwrap() * (widths.len() - 1) as f64;
        let html=format!("<!doctype html><body id=u style='margin:0;height:1000px'><div id=w style='position:absolute;left:40px;top:30px'><div id=g style='display:grid;width:{width}px;grid-template-columns:{columns}{row_style}'>{items}</div></div></body>");
        let tree = Tree::parse(&html);
        let children = light_children(&tree);
        let capture = capture_light(&tree, &children);
        let matched = super::testing::prematch(&tree, "", 240.0);
        let origins: Vec<_> = matched
            .iter()
            .map(|(origin, rules)| OriginRules {
                origin: *origin,
                rules: rules.iter().map(Some).collect(),
            })
            .collect();
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let style = LiveStyle {
            tree: live(&tree, &provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = SnapshotInputs {
            width: 240.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let (snapshot, styles) = snapshot_with_stacking_contexts_no_generated_content(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |nodes| Ok(super::testing::collect(nodes)),
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (i, name) in ["g", "p", "f", "u"].into_iter().enumerate() {
            let rect = metrics::element_geometry(&snapshot, id(name))
                .unwrap()
                .bounds;
            for (key, offsets) in [
                ("initial", BTreeMap::new()),
                (
                    "scrolled",
                    BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
                ),
            ] {
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                let got = [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ];
                let want = case[key][i].as_array().unwrap();
                for (a, b) in got.into_iter().zip(want) {
                    assert!(
                        (f64::from(a) - b.as_f64().unwrap()).abs() < 0.001,
                        "{name} {key}: {case}"
                    );
                }
            }
        }
        let r = case["initial"][2].as_array().unwrap();
        let point = [
            r[0].as_f64().unwrap() + r[2].as_f64().unwrap() / 2.0,
            r[1].as_f64().unwrap() + r[3].as_f64().unwrap() / 2.0,
        ];
        let hits = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).unwrap();
        assert_eq!(hits.first() == Some(&id("f")), case["hit"] == "f", "{case}");
        if widths == [40, 40, 40] && owner == 0 && case["left"] == "5px" {
            let mut reordered = children.clone();
            reordered
                .get_mut(&tree.get_element_by_id("g").unwrap())
                .unwrap()
                .swap(0, 2);
            let fresh_capture = capture_light(&tree, &reordered);
            let fresh_provider = |h: Handle| reordered.get(&h).map_or(&[][..], Vec::as_slice);
            let fresh_style = LiveStyle {
                tree: live(&tree, &fresh_provider),
                origins: &origins,
                scope_depth: &|_| Ok(0),
                inline_override: &|_| None,
                inline_declarations: &|text| Ok(parse_declarations(text)),
            };
            let (fresh_snapshot, fresh_styles) =
                snapshot_with_stacking_contexts_no_generated_content(
                    &fresh_style,
                    &fresh_capture,
                    &LiveOptions { layout_scale: 1.0 },
                    &[],
                    |nodes| Ok(super::testing::collect(nodes)),
                    &inputs,
                    &mut Diagnostics::default(),
                )
                .unwrap();
            assert_ne!(
                metrics::element_geometry(&snapshot, id("f"))
                    .unwrap()
                    .bounds,
                metrics::element_geometry(&fresh_snapshot, id("f"))
                    .unwrap()
                    .bounds
            );
            assert!(scroll::scroll_translation(
                &snapshot,
                &fresh_styles,
                id("f"),
                &BTreeMap::new()
            )
            .is_err());
            assert!(
                hit::elements_at_point(&snapshot, &fresh_styles, &BTreeMap::new(), point).is_err()
            );
        }
    }
}

#[test]
fn many_grid_tracks_reject_unproven_profiles() {
    let item = "<div style='width:40px;height:80px'></div>";
    let owner = "<div style='width:40px;height:80px;transform:translate(1px,0)'><div style='position:fixed;left:5px;top:7px;width:20px;height:10px'></div></div>";
    let check = |columns: &str, width: usize, siblings: &str| {
        let html = format!("<!doctype html><body><div style='display:grid;width:{width}px;grid-template-columns:{columns}'>{owner}{siblings}</div></body>");
        assert!(grid_snapshot_with_proof(&html).is_err(), "{html}");
    };
    check("40px 40px 40px 40px 40px", 201, &item.repeat(4));
    check("40px 40px 40px", 160, &item.repeat(3));
    check("40px 40.5px 39.5px", 120, &item.repeat(2));
    let content =
        "<div style='width:40px;height:80px'><div style='width:10px;height:10px'></div></div>";
    check("40px 40px 40px", 120, &format!("{item}{content}"));
    check("40px 40px 40px", 120, &content.repeat(2));
    let bad = "<div style='width:40px;height:80px;grid-column:3'></div>";
    check("40px 40px 40px", 120, &format!("{item}{bad}"));
}

#[test]
fn multi_flex_content_auto_min_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-auto-min-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-auto-min-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap_or_else(|e| panic!("{case:?}: {e:?}"));
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let r = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [r.x, r.y, r.width, r.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{case:?} {name}: {got} vs {want}"
                );
            }
        }
    }
}

#[test]
fn multi_flex_auto_min_rejects_unproven_mixed_paths() {
    let html = "<body style='margin:0'><div style='display:flex;width:60px;height:80px'><div id=fixed-owner style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div><div style='width:40px;height:80px'><div style='width:10px;height:20px'></div></div></div><div style='display:flex;width:60px;height:80px'><div id=absolute-owner style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:absolute;left:50%;top:50%;width:25%;height:50%'></div></div><div style='width:40px;height:80px'><div style='width:10px;height:20px'></div></div></div></body>";
    // Multiple visible sibling paths lack a shared source proof and fail closed.
    assert!(grid_snapshot_with_proof(html).is_err());
}

fn grid_snapshot_without_proof(html: &str) -> Result<LayoutSnapshot, LiveError> {
    let tree = Tree::parse(html);
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |_| Ok(()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .map(|(snapshot, ())| snapshot)
}

#[test]
fn multi_flex_auto_min_requires_generated_content_proof() {
    let html = "<body style='margin:0'><div style='display:flex;width:60px;height:80px'><div style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div><div style='width:40px;height:80px'><div style='width:10px;height:20px'></div></div></div></body>";
    assert!(grid_snapshot_without_proof(html).is_err());
    assert!(grid_snapshot_with_proof(html).is_ok());
}

#[test]
fn multi_flex_auto_min_multiple_leaves_match_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-auto-min-leaves-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-auto-min-leaves-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap_or_else(|e| panic!("{case:?}: {e:?}"));
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let r = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [r.x, r.y, r.width, r.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{case:?} {name}: {got} vs {want}"
                );
            }
        }
    }
}

#[test]
fn multi_flex_auto_min_multiple_leaves_rejects_unproven_profiles() {
    let html = |leaves: &str| {
        format!("<body style='margin:0'><div style='display:flex;width:60px;height:80px'><div style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div><div style='width:40px;height:80px'>{leaves}</div></div></body>")
    };
    let leaf = "<div style='width:10px;height:2px'></div>";
    assert!(grid_snapshot_with_proof(&html(&leaf.repeat(9))).is_err());
    assert!(grid_snapshot_with_proof(&html(&format!(
        "{leaf}<div style='width:1000001px;height:2px'></div>"
    )))
    .is_err());
    assert!(grid_snapshot_with_proof(&html(&format!(
        "{leaf}<div style='width:var(--x);height:2px'></div>"
    )))
    .is_err());
    assert!(grid_snapshot_with_proof(&html(&format!(
        "{leaf}<div style='width:20px;height:2px;overflow:auto'></div>"
    )))
    .is_err());
    assert!(grid_snapshot_without_proof(&html(&leaf.repeat(2))).is_err());
}

#[test]
fn multi_flex_auto_min_multiple_leaves_rejects_stale_source() {
    use crate::cssom_view::scroll;
    use std::collections::BTreeMap;
    let html = "<body style='margin:0'><div style='display:flex;width:60px;height:80px'><div style='width:40px;height:80px;transform:translate(1px,0px)'><div id=f style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div><div style='width:40px;height:80px'><div id=a style='width:10px;height:2px'></div><div id=b style='width:20px;height:2px'></div></div></div></body>";
    let tree = Tree::parse(html);
    let children = light_children(&tree);
    let captured = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 200.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let (snap, mut styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    for name in ["a", "b"] {
        let saved = styles.get(&id(name)).unwrap().style.clone();
        styles.get_mut(&id(name)).unwrap().style = crate::ComputedStyle::default();
        assert!(scroll::scroll_translation(&snap, &styles, id("f"), &BTreeMap::new()).is_err());
        styles.get_mut(&id(name)).unwrap().style = saved;
    }
}

#[test]
fn host_evidence_auto_fixed_order_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-auto-order-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-auto-order-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 12);
    for case in oracle["cases"].as_array().unwrap() {
        host_evidence_auto_fixed_order_matches_chrome_case(case);
    }
}

fn host_evidence_auto_fixed_order_matches_chrome_case(case: &serde_json::Value) {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let mut flows = vec![
        "<div id=a style='height:30px'></div>",
        "<div id=b style='height:50px'></div>",
    ];
    let fixed = format!(
        "<div id=f style='position:fixed;left:5px;top:{};width:20px;height:50%'></div>",
        case["top"].as_str().unwrap()
    );
    flows.insert(case["fixedIndex"].as_u64().unwrap() as usize, &fixed);
    let html = format!("<!doctype html><body id=u style='margin:0;height:1000px'><div id=p style='position:absolute;left:40px;top:30px;width:100px;overflow:{};transform:translate(1px,2px)'>{}</div></body>",case["overflow"].as_str().unwrap(),flows.join(""));
    let tree = Tree::parse(&html);
    let children = light_children(&tree);
    let capture = capture_light(&tree, &children);
    let matched = super::testing::prematch(&tree, "", 240.0);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
    let style = LiveStyle {
        tree: live(&tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 240.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    if auto_fixed_guard_case(case, "hidden") {
        assert!(snapshot(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default()
        )
        .is_err());
    }
    let (snapshot, styles) = snapshot_with_stacking_contexts_no_generated_content(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        &[],
        |nodes| Ok(super::testing::collect(nodes)),
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap_or_else(|e| panic!("{case}: {e:?}"));
    let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
    for (i, name) in ["p", "a", "b", "f", "u"].into_iter().enumerate() {
        let rect = metrics::element_geometry(&snapshot, id(name))
            .unwrap()
            .bounds;
        for (key, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            let shift = scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
            let got = [
                rect.x - shift[0],
                rect.y - shift[1],
                rect.width,
                rect.height,
            ];
            let want = case[key][i].as_array().unwrap();
            for (a, b) in got.into_iter().zip(want) {
                assert!(
                    (f64::from(a) - b.as_f64().unwrap()).abs() < 0.001,
                    "{name} {key}: {case}"
                );
            }
        }
    }
    let r = case["initial"][3].as_array().unwrap();
    let point = [
        r[0].as_f64().unwrap() + r[2].as_f64().unwrap() / 2.0,
        r[1].as_f64().unwrap() + r[3].as_f64().unwrap() / 2.0,
    ];
    let hits = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point).unwrap();
    assert_eq!(hits.first() == Some(&id("f")), case["hit"] == "f", "{case}");
    if auto_fixed_guard_case(case, "visible") {
        let mut reordered = children.clone();
        reordered
            .get_mut(&tree.get_element_by_id("p").unwrap())
            .unwrap()
            .swap(1, 2);
        let fresh_capture = capture_light(&tree, &reordered);
        let fresh_provider = |h: Handle| reordered.get(&h).map_or(&[][..], Vec::as_slice);
        let fresh_style = LiveStyle {
            tree: live(&tree, &fresh_provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        let (fresh, ()) = snapshot_with_stacking_contexts_no_generated_content(
            &fresh_style,
            &fresh_capture,
            &LiveOptions { layout_scale: 1.0 },
            &[],
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap();
        assert_ne!(
            metrics::element_geometry(&snapshot, id("a"))
                .unwrap()
                .bounds,
            metrics::element_geometry(&fresh, id("a")).unwrap().bounds
        );
    }
}

#[test]
fn multi_flex_auto_min_frozen_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-auto-min-freeze-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-auto-min-freeze-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap_or_else(|e| panic!("{case:?}: {e:?}"));
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let r = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [r.x, r.y, r.width, r.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{case:?} {name}: {got} vs {want}"
                );
            }
        }
    }
}

#[test]
fn multi_flex_auto_min_freeze_rejects_oversubscribed_minima() {
    for justify in ["center", "end", "flex-end"] {
        let html = format!("<body style='margin:0'><div style='display:flex;width:60px;height:80px;justify-content:{justify}'><div style='width:40px;height:80px;transform:translate(1px,0px)'><div style='position:fixed;left:50%;top:50%;width:25%;height:50%'></div></div><div style='width:40px;height:80px'><div style='width:40px;height:2px'></div></div><div style='width:40px;height:80px'><div style='width:40px;height:2px'></div></div></div></body>");
        assert!(grid_snapshot_with_proof(&html).is_err(), "{justify}");
        let odd = html
            .replace("width:40px;height:2px", "width:30px;height:2px")
            .replacen("width:30px;height:2px", "width:30.015625px;height:2px", 1);
        assert!(
            grid_snapshot_with_proof(&odd).is_err(),
            "{justify} fractional"
        );
    }
}

#[test]
fn multi_flex_auto_min_capped_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-auto-min-clamp-chrome158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["binarySha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-auto-min-clamp-chrome-control.mjs"
            ))
        )
    );
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["markup"].as_str().unwrap();
        let tree = Tree::parse(html);
        let snap = grid_snapshot_with_proof(html).unwrap_or_else(|e| panic!("{case:?}: {e:?}"));
        for (index, name) in ["b", "f"].into_iter().enumerate() {
            let id = source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
            let r = crate::cssom_view::metrics::element_geometry(&snap, id)
                .unwrap()
                .bounds;
            for (got, want) in [r.x, r.y, r.width, r.height]
                .into_iter()
                .zip(case["rects"][index].as_array().unwrap())
            {
                assert!(
                    (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                    "{case:?} {name}: {got} vs {want}"
                );
            }
        }
    }
}

#[test]
fn coverage_live_layer_wrapper_preserves_ranks_callbacks_and_validation() {
    let doc = Styled::new("<!doctype html><body style='display:block;margin:0'><div id=x style='display:block;height:10px'></div></body>");
    let target = doc.el("x");
    let first = rule("width:20px;color:red", &[target], (0, 1, 0));
    let second = rule("width:30px;color:blue", &[target], (0, 1, 0));
    let origins = [OriginRules {
        origin: CascadeOrigin::Author,
        rules: vec![Some(&first), Some(&second)],
    }];
    let provider = |h: Handle| doc.children.get(&h).map_or(&[][..], Vec::as_slice);
    let capture = capture_light(&doc.tree, &doc.children);
    let style = LiveStyle {
        tree: live(&doc.tree, &provider),
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(parse_declarations(text)),
    };
    let ranks = [vec![Some(1), Some(0)]];
    let contexts = [source_id(DOCUMENT, target)];
    let layers = LiveLayerPositions {
        origins: &ranks,
        context_sources: &contexts,
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 200.0,
        height: 200.0,
        fonts: &fonts,
        images: &images,
    };
    let calls = std::cell::Cell::new(0);
    let (snapshot, values) = snapshot_with_layer_positions(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        &layers,
        |nodes| {
            calls.set(calls.get() + 1);
            Ok(super::testing::collect(nodes))
        },
        &inputs,
        &mut Diagnostics::default(),
    )
    .unwrap();
    assert_eq!(calls.get(), 1);
    let resolved = &values[&source_id(DOCUMENT, target)].style;
    assert_eq!(resolved.get("width"), Some("20px"));
    assert_eq!(resolved.get("color"), Some("red"));
    let border = snapshot
        .source(source_id(DOCUMENT, target))
        .unwrap()
        .fragment_indices
        .iter()
        .map(|&index| &snapshot.fragments()[index])
        .find(|fragment| fragment.kind == GeometryKind::BorderBox)
        .unwrap();
    assert_eq!(
        [
            border.transformed_bounds.width,
            border.transformed_bounds.height
        ],
        [20.0, 10.0]
    );
    let error = snapshot_with_layer_positions(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        &layers,
        |_| Err::<(), _>("host cascade veto".to_owned()),
        &inputs,
        &mut Diagnostics::default(),
    )
    .err();
    assert_eq!(
        error,
        Some(LiveError::Embedder("host cascade veto".to_owned()))
    );
    let bad_layers = LiveLayerPositions {
        origins: &[],
        context_sources: &contexts,
    };
    let error = snapshot_with_layer_positions(
        &style,
        &capture,
        &LiveOptions { layout_scale: 1.0 },
        &bad_layers,
        |_| {
            calls.set(calls.get() + 1);
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    )
    .err();
    assert_eq!(
        error,
        Some(LiveError::Embedder(
            "native layer metadata is invalid".to_owned()
        ))
    );
    assert_eq!(calls.get(), 1);
    let foreign = [source_id(DOCUMENT + 1, target)];
    let foreign_layers = LiveLayerPositions {
        origins: &ranks,
        context_sources: &foreign,
    };
    assert_eq!(
        snapshot_with_layer_positions(
            &style,
            &capture,
            &LiveOptions { layout_scale: 1.0 },
            &foreign_layers,
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default(),
        )
        .err(),
        Some(invalid_context())
    );
}

fn coverage_live_styled<'a>(
    tree: &'a Tree,
    provider: &'a dyn Fn(Handle) -> &'a [Handle],
    capture: &LiveCapture,
) -> Vec<StyledNode> {
    super::style::style(
        &LiveStyle {
            tree: live(tree, provider),
            origins: &[],
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        },
        capture,
    )
    .unwrap()
}

#[test]
fn coverage_live_witness_rejects_real_oversized_capture_and_path_totals() {
    for count in [64, 4096] {
        let doc = Styled::new(&format!(
            "<!doctype html><body style='display:grid'>{}</body>",
            "<i></i>".repeat(count)
        ));
        let provider = |h: Handle| doc.children.get(&h).map_or(&[][..], Vec::as_slice);
        let capture = capture_light(&doc.tree, &doc.children);
        let styled = coverage_live_styled(&doc.tree, &provider, &capture);
        assert_eq!(capture.identities.len() > 4096, count == 4096);
        assert_eq!(
            grid_capture_witness(&styled, &capture).is_some(),
            count == 64
        );
    }
    let doc = Styled::new(&format!(
        "<!doctype html><body style='display:grid'>{}<section>{}</section>{}</body>",
        "<div>".repeat(70),
        "<i></i>".repeat(600),
        "</div>".repeat(70)
    ));
    let provider = |h: Handle| doc.children.get(&h).map_or(&[][..], Vec::as_slice);
    let capture = capture_light(&doc.tree, &doc.children);
    assert!(capture.identities.len() < 4096);
    assert!(capture
        .identities
        .iter()
        .all(|identity| identity.path.len() <= 128));
    assert!(
        capture
            .identities
            .iter()
            .map(|identity| identity.path.len())
            .sum::<usize>()
            > 32768
    );
    let styled = coverage_live_styled(&doc.tree, &provider, &capture);
    assert!(grid_capture_witness(&styled, &capture).is_none());
}

#[test]
fn coverage_live_witness_rejects_host_composition_changes_at_budget_boundaries() {
    // Each document is real. Only the public composed-children callback changes
    // between capture and styling; the witness must reject the stale provenance.
    for (depth, children, expected_path) in [(0, 4096, 3), (125, 1, 128), (70, 600, 73)] {
        let doc = Styled::new(&format!(
            "<!doctype html><body style='display:grid'>{}<section id=branch>{}</section>{}</body>",
            "<div>".repeat(depth),
            "<i></i>".repeat(children),
            "</div>".repeat(depth)
        ));
        let branch = doc.el("branch");
        let mut hidden = doc.children.clone();
        hidden.insert(branch, Vec::new());
        let reveal = std::cell::Cell::new(false);
        let provider = |h: Handle| {
            let children = if reveal.get() { &doc.children } else { &hidden };
            children.get(&h).map_or(&[][..], Vec::as_slice)
        };
        let capture = capture(&live(&doc.tree, &provider)).unwrap();
        let branch_path = capture
            .identities
            .iter()
            .find(|identity| identity.id == source_id(DOCUMENT, branch))
            .unwrap()
            .path
            .len();
        assert_eq!(branch_path, expected_path);
        let before = coverage_live_styled(&doc.tree, &provider, &capture);
        assert!(grid_capture_witness(&before, &capture).is_some());
        reveal.set(true);
        assert_eq!(capture.tree_version, doc.tree.version);
        let after = coverage_live_styled(&doc.tree, &provider, &capture);
        assert_ne!(before, after);
        assert!(grid_capture_witness(&after, &capture).is_none());
    }
}

#[test]
fn real_image_paint_keeps_its_kind_and_inset_rect_in_layer_capture() {
    use crate::layout_snapshot::{LayerCaptureIdentity, LayerFragmentKind};
    let (tree, snapshot, _) = super::testing::layout(
        "<!doctype html><img id=image src='data:image/png;base64,iVBORw0KGgo' style='display:block;width:8px;height:6px;padding:3px'>",
        "body{margin:0}",
        (200.0, 200.0),
        Some(1.0),
    );
    let source = super::testing::id(&tree, "#image");
    let capture = snapshot.capture_layer_stack(
        LayerCaptureIdentity {
            snapshot_id: 1,
            frame_id: 2,
            document_id: 3,
            revision: 4,
        },
        usize::MAX,
    );
    let items: Vec<_> = capture
        .items
        .iter()
        .filter(|item| item.source_id == Some(source.0))
        .collect();
    assert_eq!(items.len(), 2);
    let border = items
        .iter()
        .find(|item| item.kind == LayerFragmentKind::BorderBox)
        .unwrap();
    let paint = items
        .iter()
        .find(|item| item.kind == LayerFragmentKind::ImagePaint)
        .unwrap();
    assert_eq!(border.border_or_fragment_rect, [0.0, 0.0, 14.0, 12.0]);
    assert_eq!(paint.border_or_fragment_rect, [3.0, 3.0, 8.0, 6.0]);
    assert_eq!(paint.layout_node_id, border.layout_node_id);
    assert_ne!(paint.fragment_id, border.fragment_id);
}

#[test]
fn layered_quirks_paragraph_keeps_ua_margin_provenance_after_author_rollback() {
    use crate::style::{CascadeOrigin, UA_QUIRKY_MARGIN_START};
    for (doctype, author_css, expected_ua) in [
        ("", "", true),
        ("", "margin-top:1em", false),
        ("", "margin-top:revert", true),
        ("<!doctype html>", "", false),
    ] {
        let tree = Tree::parse(&format!("{doctype}<p id=p>text</p>"));
        let target = tree.get_element_by_id("p").unwrap();
        let children = light_children(&tree);
        let capture = capture_light(&tree, &children);
        assert_eq!(capture.quirks, doctype.is_empty());
        let provider = |h: Handle| children.get(&h).map_or(&[][..], Vec::as_slice);
        let rule = |css: &str| PreMatched {
            depth: 0,
            declarations: parse_declarations(css),
            targets: vec![MatchedTarget {
                source: source_id(DOCUMENT, target),
                specificity: (0, 0, 1),
            }],
        };
        let ua = rule("display:block;margin-top:1em");
        let author = rule(author_css);
        let origins = [
            OriginRules {
                origin: CascadeOrigin::UserAgent,
                rules: vec![Some(&ua)],
            },
            OriginRules {
                origin: CascadeOrigin::Author,
                rules: vec![Some(&author)],
            },
        ];
        let style = LiveStyle {
            tree: live(&tree, &provider),
            origins: &origins,
            scope_depth: &|_| Ok(0),
            inline_override: &|_| None,
            inline_declarations: &|text| Ok(parse_declarations(text)),
        };
        let nodes = super::style::style_with_layers(
            &style,
            &capture,
            Some(&[vec![Some(0)], vec![Some(0)]]),
        )
        .unwrap();
        let styles = super::testing::collect(&nodes);
        let resolved = &styles[&source_id(DOCUMENT, target)].style;
        assert_eq!(resolved.get("margin-top"), Some("1em"));
        let mask: u8 = resolved
            .get(UA_QUIRKY_MARGIN_START)
            .map_or(0, |value| value.parse().unwrap());
        assert_eq!(mask & 1 != 0, expected_ua, "{doctype:?}/{author_css}");
    }
}

fn flex_wrap_guard_case(count: usize, owner: usize, case: &serde_json::Value) -> bool {
    count == 2 && owner == 0 && case["left"] == "5px" && case["top"] == "0px"
}
fn grid_guard_case(widths: [u64; 2], owner: usize, case: &serde_json::Value) -> bool {
    widths == [50, 50] && owner == 0 && case["left"] == "5px"
}
fn auto_fixed_guard_case(case: &serde_json::Value, overflow: &str) -> bool {
    case["fixedIndex"] == 0 && case["top"] == "50%" && case["overflow"] == overflow
}

#[test]
fn percentage_row_basis_matches_chrome158() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/fixed-flex-percent-basis-chrome158-v2.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../../scripts/fixed-flex-percent-basis-chrome-control.mjs"
            ))
        )
    );
    assert_eq!(oracle["cases"].as_array().unwrap().len(), 280);
    for case in oracle["cases"].as_array().unwrap() {
        let html = case["html"].as_str().unwrap();
        let tree = Tree::parse(html);
        let (snapshot, styles) =
            grid_snapshot_with_proof_and_styles(html).unwrap_or_else(|e| panic!("{case}: {e:?}"));
        let id = |name| source_id(DOCUMENT, tree.get_element_by_id(name).unwrap());
        for (sample, offsets) in [
            ("initial", BTreeMap::new()),
            (
                "scrolled",
                BTreeMap::from([(scroll::VIEWPORT, [0.0, 20.0])]),
            ),
        ] {
            for (index, name) in ["g", "p", "f", "s"].into_iter().enumerate() {
                let rect = metrics::element_geometry(&snapshot, id(name))
                    .unwrap()
                    .bounds;
                let shift =
                    scroll::scroll_translation(&snapshot, &styles, id(name), &offsets).unwrap();
                for (got, want) in [
                    rect.x - shift[0],
                    rect.y - shift[1],
                    rect.width,
                    rect.height,
                ]
                .into_iter()
                .zip(case[sample]["rects"][index].as_array().unwrap())
                {
                    assert!(
                        (f64::from(got) - want.as_f64().unwrap()).abs() < 0.001,
                        "{case}: {sample} {name} got {got} expected {want}"
                    );
                }
            }
            let rect = case[sample]["rects"][2].as_array().unwrap();
            let point = [
                rect[0].as_f64().unwrap() + rect[2].as_f64().unwrap() / 2.0,
                rect[1].as_f64().unwrap() + rect[3].as_f64().unwrap() / 2.0,
            ];
            let hits = hit::elements_at_point(&snapshot, &styles, &offsets, point).unwrap();
            let top = ["g", "p", "f", "s"]
                .into_iter()
                .find(|name| hits.first() == Some(&id(name)))
                .unwrap_or("");
            assert_eq!(
                top,
                case[sample]["hit"].as_str().unwrap(),
                "{case}: {sample}"
            );
        }
    }
}

#[test]
fn percentage_row_basis_retains_profile_and_freshness_guards() {
    use crate::cssom_view::{hit, scroll};
    use std::collections::BTreeMap;
    let html = "<!doctype html><body style='margin:0'><div id=g style='display:flex;width:100px;height:40px;column-gap:20px'><div id=s style='width:40px;height:40px;flex-basis:25%'></div><div id=p style='width:40px;height:40px;flex-basis:50%;overflow:hidden;transform:translate(1px,2px)'><div id=f style='position:fixed;left:25%;top:25%;width:50%;height:50%'></div></div></div></body>";
    let tree = Tree::parse(html);
    let fixed = source_id(DOCUMENT, tree.get_element_by_id("f").unwrap());
    let (snapshot, original) = grid_snapshot_with_proof_and_styles(html).unwrap();
    assert!(grid_snapshot_without_proof(html).is_err());
    for (before, after) in [
        ("width:100px", "width:auto"),
        ("width:100px", "width:100%"),
        ("width:100px", "width:99.999999999999px"),
        ("width:100px", "width:100.000000000001px"),
        ("width:100px", "width:100px;min-width:120px"),
        ("width:100px", "width:100px;max-width:80px"),
        ("width:100px", "width:100px;padding:1px"),
        (
            "width:100px",
            "width:100px;border:1px solid black;box-sizing:border-box",
        ),
        ("display:flex;", "display:flex;flex-wrap:wrap;"),
        ("display:flex;", "display:flex;flex-direction:column;"),
        ("flex-basis:50%", "flex-basis:33.333%"),
        ("flex-basis:50%", "flex-basis:49.999999999999%"),
        ("flex-basis:50%", "flex-basis:50.000000000001%"),
        ("flex-basis:50%", "flex-basis:calc(50% + 1px)"),
        ("flex-basis:50%", "flex:var(--flex,0 1 50%)"),
        ("flex-basis:50%", "flex-basis:var(--basis,50%)"),
        // Non-integer / out-of-range `order` still breaks the proof even
        // though the bounded [-100, 100] integer form rides a separate path.
        ("flex-basis:50%", "flex-basis:50%;order:1.5"),
        ("flex-basis:50%", "flex-basis:50%;order:101"),
        ("flex-basis:50%", "flex-basis:50%;padding:1px"),
    ] {
        let changed = html.replace(before, after);
        assert!(grid_snapshot_with_proof(&changed).is_err(), "{after}");
    }
    for (before, after) in [
        ("width:100px", "width:120px"),
        ("flex-basis:50%", "flex-basis:25%"),
        ("column-gap:20px", "column-gap:10px"),
        ("flex-basis:25%", "flex-basis:25%;font-size:20px"),
    ] {
        let (_, changed_styles) =
            grid_snapshot_with_proof_and_styles(&html.replace(before, after)).unwrap();
        assert!(
            scroll::scroll_translation(&snapshot, &changed_styles, fixed, &BTreeMap::new())
                .is_err(),
            "{after}"
        );
        assert!(
            hit::elements_at_point(&snapshot, &changed_styles, &BTreeMap::new(), [65.0, 20.0])
                .is_err(),
            "{after}"
        );
    }
    for outer in [
        "display:flex;width:80px",
        "display:grid;width:80px;grid-template-columns:80px",
    ] {
        let nested = html
            .replace("<div id=g", &format!("<div style='{outer}'><div id=g"))
            .replace("</body>", "</div></body>");
        assert!(grid_snapshot_with_proof(&nested).is_err(), "{outer}");
    }
    assert!(scroll::scroll_translation(&snapshot, &original, fixed, &BTreeMap::new()).is_ok());
}

#[test]
fn percentage_row_basis_rejects_stale_actual_composition_order_and_removed_sources() {
    use crate::cssom_view::{hit, metrics, scroll};
    use std::collections::BTreeMap;
    let html = "<!doctype html><body style='margin:0'><div id=g style='display:flex;width:100px;height:40px;column-gap:20px'><div id=s style='width:40px;height:40px;flex-basis:25%'></div><div id=p style='width:40px;height:40px;flex-basis:50%;overflow:hidden;transform:translate(1px,2px)'><div id=f style='position:fixed;left:25%;top:25%;width:50%;height:50%'></div></div></div></body>";
    let tree = Tree::parse(html);
    let fixed = source_id(DOCUMENT, tree.get_element_by_id("f").unwrap());
    let sibling = source_id(DOCUMENT, tree.get_element_by_id("s").unwrap());
    let children = light_children(&tree);
    let (snapshot, original) = grid_snapshot_for_tree_and_children(&tree, &children).unwrap();
    let mut reordered = children.clone();
    reordered
        .get_mut(&tree.get_element_by_id("g").unwrap())
        .unwrap()
        .swap(0, 1);
    let (fresh, fresh_styles) = grid_snapshot_for_tree_and_children(&tree, &reordered).unwrap();
    assert_ne!(
        metrics::element_geometry(&snapshot, fixed).unwrap().bounds,
        metrics::element_geometry(&fresh, fixed).unwrap().bounds
    );
    assert!(scroll::scroll_translation(&snapshot, &fresh_styles, fixed, &BTreeMap::new()).is_err());
    assert!(
        hit::elements_at_point(&snapshot, &fresh_styles, &BTreeMap::new(), [65.0, 20.0]).is_err()
    );
    let (_, mut missing_source) = grid_snapshot_for_tree_and_children(&tree, &children).unwrap();
    missing_source.remove(&sibling);
    assert!(
        scroll::scroll_translation(&snapshot, &missing_source, fixed, &BTreeMap::new()).is_err()
    );
    let (_, mut unknown_order) = grid_snapshot_for_tree_and_children(&tree, &children).unwrap();
    unknown_order
        .get_mut(&sibling)
        .unwrap()
        .style
        .clear_native_source_order();
    assert!(
        scroll::scroll_translation(&snapshot, &unknown_order, fixed, &BTreeMap::new()).is_err()
    );
    assert!(scroll::scroll_translation(&snapshot, &original, fixed, &BTreeMap::new()).is_ok());
}
