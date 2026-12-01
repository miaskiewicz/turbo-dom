//! Offline mechanism/latency receipt; full preparation and verification are separate.
use std::{fmt::Write, rc::Rc, time::Instant};
use turbo_dom_raster::{
    CanvasDescriptor, DevicePixelRect, ImageAssets, PreparedPaintScene, PreparedScene,
    RetainedRenderConfig, RetainedRenderer, SceneOwner, ScreenshotOptions, UpdateOutcome,
    UpdateRequest, Viewport,
};

fn markup(rows: u32, changed: bool) -> String {
    let mut html = "<body style='margin:0'>".to_owned();
    for row in 0..rows {
        let color = if changed && [10, rows - 10].contains(&row) {
            "blue"
        } else {
            "red"
        };
        write!(
            html,
            "<div style='width:20px;height:20px;background:{color}'></div>"
        )
        .unwrap();
    }
    html + "</body>"
}
fn capture(html: &str, canvas: CanvasDescriptor) -> Rc<PreparedPaintScene> {
    Rc::new(
        PreparedPaintScene::from_html(
            html,
            "",
            Viewport {
                width: canvas.width,
                height: canvas.height,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        )
        .unwrap(),
    )
}
fn main() {
    let rows = std::env::args()
        .nth(1)
        .map_or(200, |v| v.parse::<u32>().expect("row count"));
    assert!((20..=1000).contains(&rows));
    let canvas = CanvasDescriptor {
        width: 512,
        height: rows * 20 + 20,
        scale: 1.0,
        background: turbo_dom_layout::Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
    };
    let owner = SceneOwner::new();
    let mut renderer = RetainedRenderer::new(RetainedRenderConfig::default()).unwrap();
    let start = Instant::now();
    let scene = capture(&markup(rows, false), canvas);
    let cold_prepare = start.elapsed().as_micros();
    let start = Instant::now();
    renderer
        .present(
            PreparedScene::new(&owner, scene, canvas).unwrap(),
            &UpdateRequest::default(),
        )
        .unwrap();
    let cold_present = start.elapsed().as_micros();
    for iteration in 0..8 {
        let start = Instant::now();
        let scene = capture(&markup(rows, iteration % 2 == 0), canvas);
        let prepare = start.elapsed().as_micros();
        let next = PreparedScene::new(&owner, scene.clone(), canvas).unwrap();
        let request = UpdateRequest {
            expected_base: renderer.revision(),
            ..Default::default()
        };
        let start = Instant::now();
        let UpdateOutcome::Applied(delta) = renderer.present(next, &request).unwrap() else {
            panic!("default fallback must apply");
        };
        let present = start.elapsed().as_micros();
        let start = Instant::now();
        let reference = scene
            .screenshot(canvas.width, canvas.height, canvas.background, canvas.scale)
            .unwrap()
            .rgba_with_work()
            .unwrap();
        let full = start.elapsed().as_micros();
        let start = Instant::now();
        assert_eq!(
            renderer
                .readback(DevicePixelRect {
                    x: 0,
                    y: 0,
                    width: canvas.width,
                    height: canvas.height
                })
                .unwrap(),
            reference.output
        );
        let verify = start.elapsed().as_micros();
        println!(
            "{}",
            serde_json::json!({"iteration":iteration,"rows":rows,"mode":format!("{:?}",delta.mode),"cold_prepare_us":cold_prepare,"cold_present_us":cold_present,"prepare_us":prepare,"present_us":present,"full_paint_us":full,"verification_us":verify,"paint_own_visits":delta.stats.paint.own_paint_visits,"full_own_visits":reference.work.own_paint_visits,"damaged_pixels":delta.stats.damaged_pixels,"output_bytes":delta.stats.output_bytes,"full_output_bytes":reference.output.rgba().len(),"peak_paint_bytes":delta.stats.peak_paint_bytes,"correctness":"pass"})
        );
    }
}
