//! Explicit diagnostic: one unchanged WPT relation and optional four-mode delivery.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use turbo_dom_layout::image::decode_png_rgba;
use turbo_dom_layout::FontRegistry;
use turbo_dom_raster::{screenshot_png_with_options, ImageAssets, ScreenshotOptions, Viewport};

const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/wpt-intrinsic-clone"
);
const SOURCE: &str = "clone-intrinsic-size.html";
const REFERENCE: &str = "clone-intrinsic-size-ref.html";

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn write(path: &Path, bytes: &[u8]) {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap()
        .write_all(bytes)
        .unwrap();
}

fn original(name: &str, manifest: &Value) -> String {
    let bytes = fs::read(Path::new(FIXTURES).join(name)).unwrap();
    let record = &manifest["resources"][format!("css/css-sizing/{name}")];
    assert_eq!(record["sha256"], sha(&bytes));
    String::from_utf8(bytes).unwrap()
}

fn render(html: &str) -> Result<Vec<u8>, String> {
    screenshot_png_with_options(
        html,
        "",
        Viewport {
            width: 800,
            height: 1200,
        },
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    )
}

fn relation(source: &str, reference: &str, out: &Path) -> Value {
    fs::create_dir(out).unwrap();
    write(&out.join("source.html"), source.as_bytes());
    write(&out.join("reference.html"), reference.as_bytes());
    let results = (render(source), render(reference));
    let (source_png, reference_png) = match results {
        (Ok(source), Ok(reference)) => (source, reference),
        (source, reference) => {
            return json!({"pass":false,
            "sourceError":source.err(),"referenceError":reference.err()})
        }
    };
    write(&out.join("source.png"), &source_png);
    write(&out.join("reference.png"), &reference_png);
    let actual = decode_png_rgba(&source_png).unwrap();
    let expected = decode_png_rgba(&reference_png).unwrap();
    assert_eq!((actual.width, actual.height), (800, 1200));
    assert_eq!((expected.width, expected.height), (800, 1200));
    let mut differences = 0;
    let mut maximum = 0;
    let mut bounds = [800, 1200, 0, 0];
    let mut diff = vec![0; actual.rgba.len()];
    let mut coordinates = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join("differences.jsonl"))
            .unwrap(),
    );
    for (index, (got, want)) in actual
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.rgba.as_chunks::<4>().0.iter())
        .enumerate()
    {
        if got == want {
            continue;
        }
        differences += 1;
        let x = index as u32 % 800;
        let y = index as u32 / 800;
        bounds = [
            bounds[0].min(x),
            bounds[1].min(y),
            bounds[2].max(x),
            bounds[3].max(y),
        ];
        for channel in 0..4 {
            let delta = got[channel].abs_diff(want[channel]);
            maximum = maximum.max(delta);
            diff[index * 4 + channel] = delta;
        }
        writeln!(
            coordinates,
            "{}",
            json!({"x":x,"y":y,"source":got,"reference":want})
        )
        .unwrap();
    }
    coordinates.flush().unwrap();
    write(&out.join("difference.rgba"), &diff);
    json!({"pass":differences==0,"differentPixels":differences,"comparedPixels":960_000,
        "bounds":(differences>0).then_some(bounds),"maximumChannelDelta":maximum,
        "sourceHtmlSha256":sha(source.as_bytes()),"referenceHtmlSha256":sha(reference.as_bytes()),
        "sourcePngSha256":sha(&source_png),"referencePngSha256":sha(&reference_png),
        "diffRgbaSha256":sha(&diff),"coordinatesSha256":sha(&fs::read(out.join("differences.jsonl")).unwrap()),
        "artifacts":out})
}

fn snapshots(manifest: &Value, original_reference: &str, out: &Path) -> Vec<Value> {
    let Some(file) = std::env::var_os("PR695_WPT_SNAPSHOTS") else {
        return Vec::new();
    };
    let rows: Vec<Value> = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert_eq!(rows.len(), 4);
    let mut results = Vec::new();
    for parser in ["native", "wasm"] {
        for mode in ["chrome", "spec"] {
            let matches: Vec<_> = rows
                .iter()
                .filter(|row| row["parser"] == parser && row["mode"] == mode)
                .collect();
            assert_eq!(matches.len(), 1);
            let row = matches[0];
            let mut html = Vec::new();
            for (key, name) in [("source", SOURCE), ("reference", REFERENCE)] {
                let bytes = fs::read(row[key].as_str().unwrap()).unwrap();
                let identity = &row[format!("{key}Identity")];
                assert_eq!(identity["snapshotSha256"], sha(&bytes));
                assert_eq!(
                    identity["sourceSha256"],
                    sha(original(name, manifest).as_bytes())
                );
                assert_eq!(identity["parser"], parser);
                assert_eq!(identity["mode"], mode);
                assert_eq!(identity["genuineParser"], true);
                assert_eq!(identity["ownedRealm"], true);
                html.push(String::from_utf8(bytes).unwrap());
            }
            let result = relation(&html[0], &html[1], &out.join(format!("{parser}-{mode}")));
            let fidelity = relation(
                &html[1],
                original_reference,
                &out.join(format!("{parser}-{mode}-reference-fidelity")),
            );
            results.push(json!({"parser":parser,"mode":mode,"result":result,
                "referenceFidelity":fidelity}));
        }
    }
    results
}

fn main() {
    let fallback = || {
        std::env::temp_dir().join(format!(
            "pr695-wpt-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    };
    let out = std::env::var_os("PR695_WPT_OUT").map_or_else(fallback, PathBuf::from);
    fs::create_dir(&out).unwrap();
    let manifest: Value = serde_json::from_str(include_str!(
        "../tests/fixtures/wpt-intrinsic-clone/manifest.json"
    ))
    .unwrap();
    let source = original(SOURCE, &manifest);
    let reference = original(REFERENCE, &manifest);
    let fonts = FontRegistry::new();
    let face = fonts.select(&["monospace"], 400, false).unwrap();
    assert!(!face.shape("aaa").is_empty());
    let direct = relation(&source, &reference, &out.join("original"));
    let delivered = snapshots(&manifest, &reference, &out);
    let pass = direct["pass"] == true
        && delivered
            .iter()
            .all(|row| row["result"]["pass"] == true && row["referenceFidelity"]["pass"] == true);
    let report = json!({"pass":pass,"originalWptTests":1,"modeDeliveryCount":delivered.len(),
        "manifest":manifest,"original":direct,"deliveries":delivered,
        "font":{"family":face.family(),"index":face.index(),"sha256":sha(face.data()),"systemFonts":false},
        "scope":"Original scriptless CSS reftest relation; delivered snapshots do not establish browser layout or DOM conformance",
        "comparison":"Full960000pixel exactRGBA, no crop, mask, tolerance or font substitution"});
    write(
        &out.join("report.json"),
        &serde_json::to_vec_pretty(&report).unwrap(),
    );
    println!("PR695_WPT_REPORT={}", out.join("report.json").display());
    assert!(
        pass,
        "Original reftest mismatch; complete raw results retained at {}",
        out.display()
    );
}
