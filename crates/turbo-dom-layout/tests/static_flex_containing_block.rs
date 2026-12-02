//! Independent Stable #583 reduction: a static flex item's local origin must not
//! be added to an absolute descendant owned by the outer containing block.
use serde_json::Value;
use turbo_dom_layout::layout_snapshot::{
    snapshot_html_styled_tree_with_text, SnapshotInputs, SourceId, SourceIdentity,
};
use turbo_dom_layout::{
    ComputedStyle, FontRegistry, ImageCtx, NoImages, StyledElement, StyledNode, Tag,
};

fn element(properties: &[(&str, &str)], children: Vec<StyledNode>) -> StyledNode {
    StyledNode::Element(StyledElement {
        tag: Tag::Html("div".into()),
        attrs: vec![],
        source: None,
        children,
        style: ComputedStyle::from_pairs(
            [("display", "block")]
                .into_iter()
                .chain(properties.iter().copied()),
        ),
    })
}

fn compare(name: &str) {
    let control: Value = serde_json::from_str(include_str!(
        "fixtures/static_flex_containing_block_chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["chrome"], "158.0.8127.88");
    assert_eq!(control["runtime"]["jsVersion"], "15.8.62.31");
    let mode = if name == "light-static-block" {
        "block"
    } else {
        "flex"
    };
    let position = if name == "light-relative" {
        "relative"
    } else {
        "static"
    };
    let item_transform = if name == "light-transformed-item" {
        "translate(0px,0px)"
    } else {
        "none"
    };
    let margin = if name == "light-static-block" {
        "30px"
    } else {
        "0px"
    };
    let forest = [element(
        &[
            ("display", mode),
            ("position", "relative"),
            ("width", "80px"),
            ("height", "60px"),
            ("transform", "translate(10px,10px)"),
        ],
        vec![
            element(
                &[("flex", "none"), ("width", "30px"), ("height", "20px")],
                vec![],
            ),
            element(
                &[
                    ("flex", "none"),
                    ("position", position),
                    ("transform", item_transform),
                    ("margin-left", margin),
                    ("width", "20px"),
                    ("height", "20px"),
                ],
                vec![element(
                    &[
                        ("position", "absolute"),
                        ("left", "50px"),
                        ("top", "30px"),
                        ("width", "10px"),
                        ("height", "10px"),
                    ],
                    vec![],
                )],
            ),
        ],
    )];
    let identities = [
        SourceIdentity {
            id: SourceId(11),
            path: vec![0],
        },
        SourceIdentity {
            id: SourceId(13),
            path: vec![0, 1],
        },
        SourceIdentity {
            id: SourceId(14),
            path: vec![0, 1, 0],
        },
    ];
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 100.0,
        height: 100.0,
        fonts: &fonts,
        images: &images,
    };
    let snapshot = snapshot_html_styled_tree_with_text(
        &forest,
        &identities,
        &inputs,
        &mut turbo_dom_layout::Diagnostics::default(),
    )
    .unwrap();
    let case = control["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap();
    for (role, source) in [
        ("context", SourceId(11)),
        ("selected", SourceId(13)),
        ("descendant", SourceId(14)),
    ] {
        let expected: Vec<f32> = case["boxes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["role"] == role)
            .unwrap()["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        let rect = snapshot
            .fragments()
            .iter()
            .find(|f| f.source_id == Some(source) && f.used_box.is_some())
            .unwrap()
            .transformed_bounds;
        assert_eq!(
            [rect.x, rect.y, rect.width, rect.height],
            expected.as_slice(),
            "{name}: {role}"
        );
    }
}

#[test]
fn static_flex_descendant_uses_nearest_outer_positioned_containing_block() {
    compare("light");
}
#[test]
fn relative_flex_item_retains_its_legitimate_descendant_containing_block() {
    compare("light-relative");
}
#[test]
fn ordinary_static_block_retains_outer_positioned_containing_block() {
    compare("light-static-block");
}

#[test]
fn static_transformed_flex_item_establishes_its_own_containing_block() {
    compare("light-transformed-item");
}
