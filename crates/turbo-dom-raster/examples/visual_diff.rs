//! Offline fixed-page comparison. No scripts run or external resources are fetched.
//! Usage: `visual_diff BEFORE.html AFTER.html EFFECTIVE.css OUTDIR [X Y WIDTH HEIGHT]`
//! The example fixes viewport 800x600, scale 1, bundled fonts, transparent canvas,
//! empty image/canvas/IDL inputs and exact RGBA policy. For live pages, freeze and
//! project CSSOM, form, shadow and animation state upstream before preparing scenes.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use turbo_dom_raster::{
    compare_prepared_screenshots, DiffCapture, DiffOptions, ImageAssets, PreparedScreenshot,
    ScreenshotOptions, ScreenshotRect, TransparentRgb, Viewport,
};

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn input(path: &str) -> Result<(String, Value), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let identity = json!({"path": path, "sha256": hash(&bytes)});
    Ok((
        String::from_utf8(bytes).map_err(|error| error.to_string())?,
        identity,
    ))
}

fn capture(args: &[String]) -> Result<(DiffCapture, Value), String> {
    if args.is_empty() {
        return Ok((DiffCapture::Canvas, json!({"mode":"prepared-canvas"})));
    }
    if args.len() != 4 {
        return Err("region requires X Y WIDTH HEIGHT".into());
    }
    let values: Result<Vec<f32>, _> = args.iter().map(|value| value.parse()).collect();
    let v = values.map_err(|error| format!("region: {error}"))?;
    let rect = ScreenshotRect {
        x: v[0],
        y: v[1],
        width: v[2],
        height: v[3],
    };
    Ok((
        DiffCapture::Region(rect),
        json!({"mode":"fixed-page-region","css_rect":v}),
    ))
}

fn bounds(bounds: Option<turbo_dom_raster::DevicePixelRect>) -> Value {
    bounds.map_or(
        Value::Null,
        |b| json!({"x":b.x,"y":b.y,"width":b.width,"height":b.height}),
    )
}

fn artifact(
    dir: &Path,
    name: &str,
    image: &turbo_dom_raster::DecodedScreenshot,
) -> Result<Value, String> {
    let png = if image.width() == 0 || image.height() == 0 {
        Value::Null
    } else {
        let bytes = image.png()?;
        std::fs::write(dir.join(name), &bytes).map_err(|error| error.to_string())?;
        json!({"file":name,"sha256":hash(&bytes)})
    };
    Ok(
        json!({"width":image.width(),"height":image.height(),"rgba_sha256":hash(image.rgba()),"png":png}),
    )
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        return Err(
            "usage: visual_diff BEFORE.html AFTER.html EFFECTIVE.css OUTDIR [X Y WIDTH HEIGHT]"
                .into(),
        );
    }
    let (before, before_id) = input(&args[0])?;
    let (after, after_id) = input(&args[1])?;
    let (css, css_id) = input(&args[2])?;
    let (capture, capture_id) = capture(&args[4..])?;
    let viewport = Viewport {
        width: 800,
        height: 600,
    };
    let mut options = ScreenshotOptions::default();
    options.omit_background = true;
    let assets = ImageAssets::new();
    let a = PreparedScreenshot::new(&before, &css, viewport, &assets, &options);
    let b = PreparedScreenshot::new(&after, &css, viewport, &assets, &options);
    let result = compare_prepared_screenshots(
        &a,
        &b,
        capture,
        &DiffOptions {
            transparent_rgb: TransparentRgb::Compare,
            masks: &[],
        },
    )?;
    let out = Path::new(&args[3]);
    std::fs::create_dir_all(out).map_err(|error| error.to_string())?;
    let report = json!({
        "schema":1,
        "inputs":{"before":before_id,"after":after_id,"effective_css":css_id},
        "renderer":renderer_identity()?,
        "capture":capture_id,
        "policy":{"viewport_css":[800,600],"device_scale":1,"full_page":false,"omit_background":true,
            "coordinate_policy":"f32 CSS inputs widened to IEEE-754 f64; evaluated endpoints round outward then clip; tiny extents may evaluate empty",
            "fonts":"bundled-only; exact font bytes included in executable identity", "image_assets":{},"canvas_assets":{},
            "idl_states":null,"media":"prepared static viewport","scroll_css":[0,0],
            "presentation":"static prepared markup and CSS; no script/animation clock execution",
            "alpha":"straight RGBA8; transparent RGB compared","dimensions":"reject mismatch; no alignment/padding/resampling","masks":[]},
        "before":artifact(out,"before.png",&result.before)?,
        "after":artifact(out,"after.png",&result.after)?,
        "diff":artifact(out,"diff.png",&result.diff.image)?,
        "before_canvas_size":result.before_canvas_size,"after_canvas_size":result.after_canvas_size,
        "before_bounds":bounds(result.before_bounds),"after_bounds":bounds(result.after_bounds),
        "metrics":{"compared_pixels":result.diff.compared_pixels,"changed_pixels":result.diff.changed_pixels,
            "changed_ratio":result.diff.changed_ratio,"changed_bounds":bounds(result.diff.changed_bounds),
            "max_channel_difference":result.diff.max_channel_difference,"mean_channel_difference":result.diff.mean_channel_difference},
        "limitations":["same-engine exact pixels; not browser parity","serialized markup alone cannot preserve shadow/CSSOM/WAAPI/live-form state","external resources are not fetched; supply decoded assets through Rust API","component anchoring and SVG region capture unsupported"]
    });
    write_report(out, &report)
}

fn write_report(out: &Path, report: &Value) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(report).map_err(|error| error.to_string())?;
    std::fs::write(out.join("report.json"), bytes).map_err(|error| error.to_string())
}

fn renderer_identity() -> Result<Value, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let executable = std::fs::read(executable).map_err(|error| error.to_string())?;
    Ok(
        json!({"crate":"turbo-dom-raster","version":env!("CARGO_PKG_VERSION"),
        "executable_sha256":hash(&executable),"features":{"avif":cfg!(feature="avif"),"jxl":cfg!(feature="jxl"),"gpu-metal":cfg!(feature="gpu-metal"),"coretext":cfg!(feature="coretext")}}),
    )
}
