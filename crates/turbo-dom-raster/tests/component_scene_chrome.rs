//! Independent Stable control: actual composed capture and visibility-only
//! isolation, not a locator crop or detached HTML re-layout.
use serde_json::Value;
use sha2::{Digest, Sha256};
use turbo_dom_layout::layout_snapshot::{SnapshotInputs, SourceId, SourceIdentity};
use turbo_dom_layout::{
    Attr, ComputedStyle, FontRegistry, ImageCtx, NoImages, StyledElement, StyledNode, Tag,
};
use turbo_dom_raster::{PaintImages, PreparedPaintScene, Viewport};

const CONTROL: &str = include_str!("fixtures/component_scene/component-scene-chrome158.json");
const PROBE: &[u8] = include_bytes!("fixtures/component-scene-probe.js");

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn node(value: &Value, path: &mut Vec<usize>, identities: &mut Vec<SourceIdentity>) -> StyledNode {
    identities.push(SourceIdentity {
        id: SourceId(value["id"].as_u64().unwrap()),
        path: path.clone(),
    });
    if let Some(text) = value["text"].as_str() {
        return StyledNode::Text(text.into());
    }
    let children = value["children"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(index, child)| {
            path.push(index);
            let output = node(child, path, identities);
            path.pop();
            output
        })
        .collect();
    let attrs = value["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|attr| Attr {
            name: attr[0].as_str().unwrap().into(),
            value: attr[1].as_str().unwrap().into(),
        })
        .collect();
    StyledNode::Element(StyledElement {
        tag: Tag::Html(value["tag"].as_str().unwrap().into()),
        attrs,
        children,
        source: None,
        style: ComputedStyle::from_pairs(
            value["style"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str().unwrap())),
        ),
    })
}

fn pixels(name: &str, isolated: bool) -> &'static [u8] {
    match (name, isolated) {
        ("light", false) => include_bytes!("fixtures/component_scene/light-full.png"),
        ("light", true) => include_bytes!("fixtures/component_scene/light-isolated.png"),
        ("light-relative", false) => {
            include_bytes!("fixtures/component_scene/light-relative-full.png")
        }
        ("light-relative", true) => {
            include_bytes!("fixtures/component_scene/light-relative-isolated.png")
        }
        ("light-transformed-item", false) => {
            include_bytes!("fixtures/component_scene/light-transformed-item-full.png")
        }
        ("light-transformed-item", true) => {
            include_bytes!("fixtures/component_scene/light-transformed-item-isolated.png")
        }
        ("light-static-block", false) => {
            include_bytes!("fixtures/component_scene/light-static-block-full.png")
        }
        ("light-static-block", true) => {
            include_bytes!("fixtures/component_scene/light-static-block-isolated.png")
        }
        ("open", false) => include_bytes!("fixtures/component_scene/open-full.png"),
        ("open", true) => include_bytes!("fixtures/component_scene/open-isolated.png"),
        ("closed", false) => include_bytes!("fixtures/component_scene/closed-full.png"),
        ("closed", true) => include_bytes!("fixtures/component_scene/closed-isolated.png"),
        _ => panic!("unknown recorded fixture"),
    }
}

fn compare_case(case_name: &str) {
    let control: Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(control["chrome"], "158.0.8127.88");
    assert_eq!(control["runtime"]["jsVersion"], "15.8.62.31");
    assert_eq!(
        control["official"]["channels"]["Stable"]["version"],
        control["chrome"]
    );
    assert_eq!(control["probeHash"], hash(PROBE));
    assert_eq!(
        control["sourceHash"],
        hash(include_bytes!("../tools/component-scene-chrome.mjs"))
    );
    assert_eq!(
        control["binaryHash"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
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
    let case = control["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == case_name)
        .unwrap();
    {
        let name = case["name"].as_str().unwrap();
        let mut identities = Vec::new();
        let forest: Vec<_> = case["forest"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(index, value)| node(value, &mut vec![index], &mut identities))
            .collect();
        let hosts: Vec<_> = case["hosts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|host| {
                assert_eq!(
                    host["guestVisible"].as_bool().unwrap(),
                    host["mode"] == "open"
                );
                SourceId(host["id"].as_u64().unwrap())
            })
            .collect();
        assert_eq!(case["activeAnimations"], 0);
        assert_eq!(case["rawShadowRootSources"], 0);
        let scene = PreparedPaintScene::from_composed_styled(
            &forest,
            &identities,
            &hosts,
            &inputs,
            PaintImages::new(),
        )
        .unwrap();
        let metadata = scene.layout().paint_metadata().unwrap();
        assert!(
            metadata.supports_component_paint(),
            "{name}: {:?}",
            metadata.unsupported_effects()
        );
        let selected_id = SourceId(case["selected"].as_u64().unwrap());
        let source = if name.starts_with("light") {
            scene.source(selected_id).unwrap()
        } else {
            scene.composed_host(selected_id).unwrap()
        };
        let selection = scene.select(&source).unwrap();
        let isolated = scene
            .component_rgba(
                &selection,
                Viewport {
                    width: 100,
                    height: 100,
                },
                1.0,
            )
            .unwrap();
        let full = scene
            .screenshot(
                100,
                100,
                turbo_dom_layout::Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                },
                1.0,
            )
            .unwrap()
            .rgba()
            .unwrap();
        for (isolated_mode, native) in [(false, &full), (true, &isolated)] {
            let png = pixels(name, isolated_mode);
            let key = if isolated_mode {
                "isolatedSha256"
            } else {
                "fullSha256"
            };
            assert_eq!(case[key], hash(png));
            let chrome = tiny_skia::Pixmap::decode_png(png).unwrap();
            for probe in case["probes"].as_array().unwrap() {
                let x = probe[0].as_u64().unwrap() as usize;
                let y = probe[1].as_u64().unwrap() as usize;
                let at = y * 100 + x;
                let expected = chrome.pixels()[at].demultiply();
                let actual = &native.rgba()[at * 4..at * 4 + 4];
                assert_eq!(
                    actual,
                    [
                        expected.red(),
                        expected.green(),
                        expected.blue(),
                        expected.alpha()
                    ],
                    "{name} isolated={isolated_mode} at {x},{y}"
                );
            }
        }
        for captured in case["boxes"].as_array().unwrap() {
            let id = SourceId(captured["id"].as_u64().unwrap());
            let native_box = scene
                .layout()
                .fragments()
                .iter()
                .find(|fragment| fragment.source_id == Some(id) && fragment.used_box.is_some())
                .unwrap()
                .transformed_bounds;
            let expected: Vec<f32> = captured["rect"]
                .as_array()
                .unwrap()
                .iter()
                .map(|value| value.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(
                [
                    native_box.x,
                    native_box.y,
                    native_box.width,
                    native_box.height
                ],
                expected.as_slice(),
                "{name} source {id:?}"
            );
        }
    }
}

#[test]
fn light_static_flex_isolation_matches_actual_chrome() {
    compare_case("light");
}
#[test]
fn positioned_flex_inverse_matches_actual_chrome() {
    compare_case("light-relative");
}
#[test]
fn ordinary_static_block_inverse_matches_actual_chrome() {
    compare_case("light-static-block");
}
#[test]
fn trusted_open_host_and_nested_closed_slot_capture_matches_actual_chrome() {
    compare_case("open");
}
#[test]
fn trusted_closed_host_and_nested_open_slot_capture_matches_actual_chrome() {
    compare_case("closed");
}

#[test]
fn transformed_static_flex_item_retains_actual_chrome_containing_block() {
    compare_case("light-transformed-item");
}
