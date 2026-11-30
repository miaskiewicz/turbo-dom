//! `cargo run -p turbo-dom-raster --example component_work`
//! Receipts count actual operation work, not elapsed time or changed pixels.
use turbo_dom_layout::Rgba;
use turbo_dom_raster::{
    ImageAssets, PreparedPaintScene, ScreenshotOptions, ScreenshotRect, Viewport,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let page = Viewport {
        width: 100,
        height: 80,
    };
    let prepared = PreparedPaintScene::from_html_with_work(
        "<html><body style='margin:0'><div style='width:20px;height:10px;background:red'></div><div style='width:20px;height:10px;background:blue'></div></body></html>",
        "", page, &ImageAssets::new(), &ScreenshotOptions::default(),
    )?;
    println!("prepare: {:?}", prepared.work);
    let scene = prepared.output;
    let source = scene.source_at_path(&[0, 1, 0])?;
    let selected = scene.select(&source)?;
    let full = scene
        .screenshot(
            100,
            80,
            Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
            1.0,
        )?
        .rgba_with_work()?;
    let component = scene.component_rgba_with_work(&selected, page, 1.0)?;
    let cropped = scene.component_region_with_work(
        &selected,
        page,
        ScreenshotRect {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 10.0,
        },
        1.0,
    )?;
    assert_eq!(prepared.work.full_context_capture_calls, 1);
    assert_eq!(component.work.full_context_capture_calls, 0);
    assert_eq!(cropped.work.paint_canvas_pixels, 8000);
    assert_eq!(cropped.work.copied_pixels, 200);
    println!(
        "full: {:?}\nselected: {:?}\ncropped selected: {:?}",
        full.work, component.work, cropped.work
    );
    // Each paint is independent. No global cache, detached relayout, live DOM
    // reads or encoding is hidden in these receipts. Cropping is still a
    // page-sized selected paint followed by an output-region copy.
    Ok(())
}
