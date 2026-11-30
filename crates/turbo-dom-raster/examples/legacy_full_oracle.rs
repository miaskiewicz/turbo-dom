//! Run unchanged on the frozen legacy and producer trees; compare decoded pixel hashes.
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
use turbo_dom_raster::{
    CanvasContent, CanvasContents, ImageAssets, PreparedScreenshot, ScreenshotMask,
    ScreenshotOptions, ScreenshotRect, Viewport,
};

fn capture(
    name: &str,
    html: &str,
    css: &str,
    view: Viewport,
    images: &ImageAssets,
    options: &ScreenshotOptions<'_>,
    out: &Path,
) {
    let snapshot = PreparedScreenshot::new(html, css, view, images, options);
    let png = snapshot.png().unwrap();
    let rgba = image::load_from_memory(&png).unwrap().to_rgba8();
    println!(
        "{name}\t{}\t{}\t{:x}",
        rgba.width(),
        rgba.height(),
        Sha256::digest(rgba.as_raw())
    );
    fs::write(out.join(format!("{name}.png")), png).unwrap();
}
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    let out = Path::new(&args[1]);
    fs::create_dir_all(out).unwrap();
    let fixture = fs::read_to_string(&args[2]).unwrap();
    let fonts = turbo_dom_layout::test_support::fixture_fonts();
    let source = tiny_skia::Pixmap::from_vec(
        vec![
            255, 0, 0, 255, 0, 128, 0, 128, 0, 0, 255, 255, 64, 64, 0, 64,
        ],
        tiny_skia::IntSize::from_wh(2, 2).unwrap(),
    )
    .unwrap();
    let images: ImageAssets = [("asset.png".into(), source.encode_png().unwrap())]
        .into_iter()
        .collect();
    let canvases: CanvasContents = [(
        0,
        CanvasContent::Rgba {
            width: 2,
            height: 2,
            pixels: vec![
                255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 255, 255, 0, 255,
            ],
        },
    )]
    .into_iter()
    .collect();
    let masks = [ScreenshotMask {
        rect: ScreenshotRect {
            x: 40.25,
            y: 24.5,
            width: 12.75,
            height: 28.5,
        },
        color: [224, 16, 160, 129],
    }];
    for (label, scale) in [("1", 1.0), ("125", 1.25), ("15", 1.5), ("2", 2.0)] {
        let mut options = ScreenshotOptions::default();
        options.fonts = Some(&fonts);
        options.device_scale = scale;
        options.omit_background = true;
        options.canvases = Some(&canvases);
        options.masks = &masks;
        capture(
            &format!("complete-{label}"),
            &fixture,
            "",
            Viewport {
                width: 200,
                height: 140,
            },
            &images,
            &options,
            out,
        );
    }
    for (label, transform) in [
        ("identity", "none"),
        ("rotate", "rotate(11deg)"),
        ("minify", "scale(.01)"),
    ] {
        let mut options = ScreenshotOptions::default();
        options.fonts = Some(&fonts);
        let css=format!("body{{margin:0}}img{{position:absolute;left:31.25px;top:29.5px;width:900px;height:900px;transform:{transform}}}");
        capture(
            label,
            "<img src='asset.png'>",
            &css,
            Viewport {
                width: 1024,
                height: 1024,
            },
            &images,
            &options,
            out,
        );
    }
    let mut options = ScreenshotOptions::default();
    options.fonts = Some(&fonts);
    capture("repeat-large","<body style='margin:0'><div style='width:1024px;height:1024px;background-image:linear-gradient(red,blue);background-size:900px 900px'></div></body>","",Viewport{width:1024,height:1024},&images,&options,out);
    let origin="<style>body{margin:0}.box{position:absolute;left:4.125px;top:16000.375px;width:30.5px;height:29.25px;background:#e735;border:1.25px solid #12c9;transform:rotate(9deg);box-shadow:2px -3px 4px #6819}.text{position:absolute;left:2.25px;top:16006.5px;font:italic 13px serif}</style><div class=box></div><div class=text>fjQ</div>";
    for (label, scale) in [("1", 1.0), ("11", 1.1), ("125", 1.25)] {
        options.device_scale = scale;
        options.omit_background = true;
        capture(
            &format!("origin-{label}"),
            origin,
            "",
            Viewport {
                width: 48,
                height: 16064,
            },
            &images,
            &options,
            out,
        );
    }
}
