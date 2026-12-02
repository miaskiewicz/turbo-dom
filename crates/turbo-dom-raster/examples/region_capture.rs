//! Full-source painting followed by a page-coordinate crop; no network access.
use turbo_dom_raster::{
    ImageAssets, PreparedScreenshot, ScreenshotOptions, ScreenshotRect, Viewport,
};

fn main() -> Result<(), String> {
    let mut options = ScreenshotOptions::default();
    options.device_scale = 2.0;
    let scene = PreparedScreenshot::new(
        "<body style='margin:0;background:#123456'><div style='width:40px;height:30px;background:red'></div>",
        "", Viewport { width: 100, height: 80 }, &ImageAssets::new(), &options,
    );
    let region = scene
        .region(ScreenshotRect {
            x: 10.25,
            y: 5.25,
            width: 20.0,
            height: 10.0,
        })?
        .ok_or("region does not intersect canvas")?;
    std::fs::write("region.png", region.image.png()?).map_err(|error| error.to_string())?;
    println!("device-pixel bounds: {:?}", region.bounds);
    Ok(())
}
