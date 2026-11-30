//! Native full-paint/crop equality and cold/prepared region-paint work receipt.
//! Timings describe this invocation; compare only in a coordinated quiet window.
use std::time::Instant;
use turbo_dom_raster::{
    ImageAssets, PreparedScreenshot, ScreenshotOptions, ScreenshotRect, Viewport,
};
fn main() -> Result<(), String> {
    let start = Instant::now();
    let html="<body style='margin:0;background:#fff'><div style='position:absolute;left:400px;top:800px;width:40px;height:35px;opacity:.7;transform:rotate(9deg);background:linear-gradient(37deg,#f003,#02d);box-shadow:8px 5px 7px #0239'></div><div style='position:absolute;left:2000px;top:3000px;width:40px;height:40px;background:red'></div>";
    let scene = PreparedScreenshot::new(
        html,
        "",
        Viewport {
            width: 2400,
            height: 4000,
        },
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    );
    let prepare = start.elapsed();
    let area = ScreenshotRect {
        x: 390.,
        y: 790.,
        width: 80.,
        height: 80.,
    };
    let start = Instant::now();
    let reference = scene.region(area)?.ok_or("empty reference")?;
    let full = start.elapsed();
    let mut runs = Vec::new();
    for _ in 0..3 {
        let start = Instant::now();
        let result = scene.paint_region(area)?.ok_or("empty region")?;
        let elapsed = start.elapsed();
        if result.region.image != reference.image {
            return Err("exact full-paint/crop differential failed".into());
        }
        runs.push(serde_json::json!({"paintMicros":elapsed.as_micros(),"canonicalCanvasPixels":result.work.paint_canvas_pixels,"returnedBytes":result.work.copied_bytes,"outputBackingBytes":result.allocations.output_bytes,"peakRequestedHeapBytes":result.allocations.peak_bytes,"cumulativeRequestedHeapBytes":result.allocations.cumulative_bytes,"sourcePixels":result.allocations.source_requested_pixels,"sourceReads":result.allocations.source_reads,"skippedOwnBoxes":result.allocations.certified_own_boxes_skipped,"planningStackBytes":result.allocations.planning_stack_bytes}));
    }
    println!(
        "{}",
        serde_json::json!({"exact":true,"prepareMicros":prepare.as_micros(),"fullPaintCropMicros":full.as_micros(),"decode":"eager during preparation; not repeated by paint_region","layout":"full-context during preparation; not repeated by paint_region","encode":"none","runs":runs})
    );
    Ok(())
}
