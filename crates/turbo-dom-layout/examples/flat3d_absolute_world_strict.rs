//! Strict diagnostic: all20 original Chrome scenes; known stock2D failure remains nonzero.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use turbo_dom_layout::cssom_view::{hit, metrics, scroll};
use turbo_dom_layout::layout_snapshot::{LayoutSnapshot, SnapshotInputs, SourceId};
use turbo_dom_layout::live::{
    self, LiveError, LiveOptions, LiveStyle, LiveTree, MatchedTarget, OriginRules, PreMatched,
};
use turbo_dom_layout::style::{parse_stylesheet, CascadeOrigin, LeveledRule, TokenSet};
use turbo_dom_layout::turbo_dom::rtdom::query::{
    match_for_cascade, CascadeSelector, LiveNavigator,
};
use turbo_dom_layout::turbo_dom::rtdom::tree::NodeType;
use turbo_dom_layout::turbo_dom::{Handle, Tree};
use turbo_dom_layout::{
    build_cascade_with_width, Diagnostics, FontRegistry, ImageCtx, NoImages, StyledNode, Tag,
};

const LIVE_UA: &str = concat!(
    // Chrome's html.css block defaults (miaskiewicz/turbo-dom#375): the layout engine
    // now defaults an unspecified `display` to `inline`, so known HTML block elements
    // take `display: block` explicitly here.
    "address,article,aside,blockquote,body,center,dd,details,dialog,dir,div,dl,dt,fieldset,figcaption,figure,footer,form,h1,h2,h3,h4,h5,h6,header,hgroup,hr,html,legend,listing,main,menu,nav,ol,option,p,plaintext,pre,search,section,summary,ul,xmp{display:block}",
    "body{margin:8px;font-family:serif}",
    "button{display:inline-block;font-family:Arial;font-size:13.3333px;font-style:normal;font-weight:400;font-stretch:normal;font-variant-caps:normal;line-height:normal;margin:0;border-width:2px;vertical-align:baseline}",
    "iframe{display:inline;border:2px inset}",
    "head,style,script,title,meta,link,base,noscript{display:none}",
);
fn light_children(tree: &Tree) -> std::collections::HashMap<Handle, Vec<Handle>> {
    let mut out = std::collections::HashMap::new();
    let mut pending = vec![tree.root()];
    while let Some(node) = pending.pop() {
        let children = tree.children(node);
        pending.extend(children.iter().copied());
        out.insert(node, children);
    }
    out
}

fn prematch(tree: &Tree, css: &str) -> [(CascadeOrigin, Vec<PreMatched>); 2] {
    let mut cascade = build_cascade_with_width(css, "", TokenSet::default(), 320.);
    let start = cascade.rules.len();
    cascade
        .rules
        .extend(
            parse_stylesheet(LIVE_UA)
                .rules
                .into_iter()
                .enumerate()
                .map(|(i, rule)| LeveledRule {
                    level: 0,
                    order: start + i,
                    rule,
                }),
        );
    cascade.rules.sort_by_key(|rule| (rule.level, rule.order));
    let elements: Vec<_> = tree
        .handles()
        .filter(|h| tree.node_type(*h) == NodeType::Element)
        .collect();
    let nav = LiveNavigator(tree);
    let mut origins = [
        (CascadeOrigin::UserAgent, Vec::new()),
        (CascadeOrigin::Author, Vec::new()),
    ];
    for rule in &cascade.rules {
        let targets = elements
            .iter()
            .filter_map(|&node| {
                let specificity = rule
                    .rule
                    .selectors
                    .selectors()
                    .iter()
                    .filter(|s| match_for_cascade(&nav, node, s))
                    .map(CascadeSelector::specificity)
                    .max()?;
                Some(MatchedTarget {
                    source: live::source_id(1, node),
                    specificity,
                })
            })
            .collect();
        origins[usize::from(rule.level > 0)].1.push(PreMatched {
            depth: 0,
            declarations: rule.rule.declarations.clone(),
            targets,
        });
    }
    origins
}

fn collect_styles(nodes: &[StyledNode], parent: Option<SourceId>, out: &mut scroll::SourceStyles) {
    for node in nodes {
        if let StyledNode::Element(element) = node {
            let id = live::source_id(1, element.source.unwrap());
            let tag = match &element.tag {
                Tag::Html(tag) => tag.clone(),
                Tag::Marker(_) => String::new(),
            };
            out.insert(
                id,
                scroll::SourceStyle {
                    style: element.style.clone(),
                    parent,
                    tag,
                    zoom: 1.,
                },
            );
            collect_styles(&element.children, Some(id), out);
        }
    }
}

fn capture(
    html: &str,
    document: u32,
) -> Result<(Tree, LayoutSnapshot, scroll::SourceStyles), live::LiveError> {
    assert_eq!(document, 1);
    let tree = Tree::parse(html);
    let children = light_children(&tree);
    let provider = |node: Handle| children.get(&node).map_or(&[][..], Vec::as_slice);
    let source = LiveTree {
        tree: &tree,
        document,
        children: &provider,
    };
    let captured = live::capture(&source)?;
    let css = tree
        .get_elements_by_tag_name("style")
        .into_iter()
        .map(|node| tree.text_content(node))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!css.is_empty());
    let matched = prematch(&tree, &css);
    let origins: Vec<_> = matched
        .iter()
        .map(|(origin, rules)| OriginRules {
            origin: *origin,
            rules: rules.iter().map(Some).collect(),
        })
        .collect();
    let style = LiveStyle {
        tree: source,
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|_| None,
        inline_declarations: &|text| Ok(turbo_dom_layout::style::parse_declarations(text)),
    };
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 320.,
        height: 240.,
        fonts: &fonts,
        images: &images,
    };
    let (snapshot, styles) = live::snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1. },
        |styled| {
            let mut out = scroll::SourceStyles::new();
            collect_styles(styled, None, &mut out);
            Ok(out)
        },
        &inputs,
        &mut Diagnostics::default(),
    )?;
    Ok((tree, snapshot, styles))
}

fn absolute_world_points(
    case: &Value,
    tree: &Tree,
    snapshot: &LayoutSnapshot,
    styles: &scroll::SourceStyles,
) -> Vec<Value> {
    let names = [
        ("html", "root"),
        ("body", "body"),
        ("div", "owner"),
        ("div", "target"),
    ];
    let ids: BTreeMap<_, _> = names
        .into_iter()
        .map(|(tag, name)| {
            let node = tree.get_element_by_id(name).unwrap();
            (live::source_id(1, node), serde_json::json!([tag, name]))
        })
        .collect();
    (0..201).map(|index| {
        let point = [case["points"][index][0].as_f64().unwrap(), case["points"][index][1].as_f64().unwrap()];
        match hit::elements_at_point(snapshot, styles, &BTreeMap::new(), point) {
            Ok(actual) => {
                let actual = actual.into_iter().map(|id| ids.get(&id).cloned().unwrap_or_else(|| serde_json::json!({"unknownSource":id.0}))).collect::<Vec<_>>();
                let actual = serde_json::json!(actual);
                serde_json::json!({"index":index,"point":point,"actual":actual,"expected":case["hits"][index],"matches":actual==case["hits"][index]})
            }
            Err(error) => serde_json::json!({"index":index,"point":point,"error":error,"matches":false}),
        }
    }).collect()
}

fn absolute_world_captured(
    case: &Value,
    tree: &Tree,
    snapshot: &LayoutSnapshot,
    styles: &scroll::SourceStyles,
) -> Value {
    let rects = ["owner", "target"].map(|name| {
        let node = tree.get_element_by_id(name).unwrap();
        let id = live::source_id(1, node);
        match metrics::element_geometry(snapshot, id) {
            Ok(geometry) => {
                let r = geometry.bounds;
                let actual = [r.x, r.y, r.width, r.height].map(f64::from);
                let expected = case[name]["rect"].as_array().unwrap();
                assert_eq!(expected.len(), 4);
                let matches = actual.iter().enumerate().all(|(i, n)| Some(*n)==expected[i].as_f64());
                serde_json::json!({"name":name,"actual":actual,"expected":expected,"matches":matches})
            }
            Err(error) => serde_json::json!({"name":name,"error":error,"matches":false}),
        }
    });
    let points = absolute_world_points(case, tree, snapshot, styles);
    assert_eq!(points.len(), 201);
    let mismatches = points.iter().filter(|row| row["matches"] != true).count();
    serde_json::json!({"capture":"supported","rects":rects,"points":points,"pointMismatches":mismatches,"matches":rects.iter().all(|r|r["matches"]==true)&&mismatches==0})
}

fn absolute_world_row(index: usize, case: &Value) -> Value {
    let required = case["kind"] == "absolute-containing-block"
        && matches!(
            case["transform"].as_str().unwrap(),
            "none" | "translate(0px,0px)"
        );
    let mut row = match capture(case["html"].as_str().unwrap(), 1) {
        Ok((tree, snapshot, styles)) => absolute_world_captured(case, &tree, &snapshot, &styles),
        Err(error) => {
            let unsupported = matches!(
                &error,
                LiveError::Snapshot(turbo_dom_layout::layout_snapshot::SvgSnapshotError::Text(
                    turbo_dom_layout::layout_snapshot::TextSnapshotError::Snapshot(
                        turbo_dom_layout::layout_snapshot::SnapshotError::UnsupportedFixedContainingBlock
                    )
                ))
            );
            serde_json::json!({"capture":"rejected","error":format!("{error:?}"),"explicitUnsupported":unsupported,"matches":!required&&unsupported})
        }
    };
    row["case"] = index.into();
    row["kind"] = case["kind"].clone();
    row["position"] = case["position"].clone();
    row["transform"] = case["transform"].clone();
    row["childTransform"] = case["childTransform"].clone();
    row["existingBasicCaptureRequired"] = required.into();
    row
}

fn run_strict() {
    const RAW: &[u8] = include_bytes!("../tests/fixtures/flat3d-absolute-world-chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(RAW)),
        "56be038b68c8daa2d09ac1877da20489472ac1ad0941d7a583bf8b5445d43bca"
    );
    let control: Value = serde_json::from_slice(RAW).unwrap();
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(
        control["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(
        control["collectorSha256"],
        "218e168c313a101e824f79896e6623abffdcb105817a5260f8fa098cf26cddc4"
    );
    let cases = control["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 20);
    let rows = cases
        .iter()
        .enumerate()
        .map(|(index, case)| {
            assert_eq!(
                case["htmlSha256"],
                format!(
                    "{:x}",
                    Sha256::digest(case["html"].as_str().unwrap().as_bytes())
                )
            );
            assert_eq!(case["points"].as_array().unwrap().len(), 201);
            assert_eq!(case["hits"].as_array().unwrap().len(), 201);
            for name in ["owner", "target"] {
                assert_eq!(case[name]["matrix"].as_array().unwrap().len(), 16);
                assert_eq!(case[name]["rect"].as_array().unwrap().len(), 4);
            }
            absolute_world_row(index, case)
        })
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 20);
    eprintln!(
        "ABSOLUTE_WORLD_ROWS={}",
        serde_json::to_string(&rows).unwrap()
    );
    assert_eq!(rows.iter().filter(|row| row["matches"]!=true).count(), 0, "all admitted geometry/full201 stacks match; unproved profiles explicitly unsupported; four basic2D controls mustcapture");
}

fn main() {
    run_strict();
}
