//! Draft UNIT module for turbo-dom-raster/src/prepared.rs. Public source paths only.
use crate::{ImageAssets, PreparedScreenshot, ScreenshotOptions, ScreenshotRect, Viewport};

fn scene(html: &str) -> PreparedScreenshot {
    PreparedScreenshot::new(
        html,
        "",
        Viewport {
            width: 120,
            height: 120,
        },
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    )
}

fn rejects_every_output(scene: &PreparedScreenshot, expected: &str) {
    assert_eq!(scene.rgba().unwrap_err(), expected);
    assert_eq!(scene.png().unwrap_err(), expected);
    assert_eq!(scene.svg().unwrap_err(), expected);
    assert_eq!(
        scene
            .region(ScreenshotRect {
                x: 0.,
                y: 0.,
                width: 100.,
                height: 100.
            })
            .unwrap_err(),
        expected,
    );
}

#[test]
fn actual_polygon_vertex_budget_rejects_all_output_apis() {
    // These are authored valid CSS vertices. No private admission state is changed.
    let mut points = vec!["0px 0px".to_owned(), "100px 0px".to_owned()];
    for y in 1..=254 {
        points.push(format!("100px {}px", y as f32 * 0.25));
    }
    let at_limit = format!(
        "<!doctype html><body style='margin:0'><div style='width:100px;height:100px;background:red;clip-path:polygon({})'></div></body>",
        points.join(","),
    );
    assert_eq!(points.len(), 256);
    assert!(
        scene(&at_limit).rgba().is_ok(),
        "256 real points remain admitted"
    );
    points.push("0px 100px".to_owned());
    let over_limit = format!(
        "<!doctype html><body style='margin:0'><div style='width:100px;height:100px;background:red;clip-path:polygon({})'></div></body>",
        points.join(","),
    );
    assert_eq!(points.len(), 257);
    rejects_every_output(
        &scene(&over_limit),
        "vector clip representation unavailable",
    );
}

#[test]
fn actual_legacy_clip_intersection_cannot_reuse_larger_polygon_reference() {
    let source = |edge| {
        format!(
        "<!doctype html><body style='margin:0'><div style='position:absolute;left:0;top:0;width:100px;height:100px;background:red;clip:rect(0px,{edge}px,{edge}px,0px);clip-path:polygon(0 0,100% 0,0 100%)'></div></body>",
    )
    };
    assert!(
        scene(&source(100)).rgba().is_ok(),
        "same reference bounds stay admitted"
    );
    // clip_region_with_inset yields 50x50; the original triangle's bounds are100x100.
    // remap_polygons must fail closed on that actual source/fragment disagreement.
    rejects_every_output(&scene(&source(50)), "polygon clip reference unavailable");
}
