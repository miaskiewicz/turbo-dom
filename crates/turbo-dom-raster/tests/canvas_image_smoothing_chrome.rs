//! `ctx.drawImage` with `imageSmoothingEnabled = true` across the three
//! `imageSmoothingQuality` levels (turbo-dom#672 wave 4). The Chrome 158 fixture
//! shows all three qualities produce byte-identical output for the integer 4x
//! downsample shape — Chrome's canvas 2D path collapses them to bilinear.
//! Admission therefore ships `low` only (four rows, byte-exact match); `medium`
//! and `high` stay rejected with typed errors because the raster's faithful
//! mipmap and `CatmullRom` samplers would diverge on a non-linear palette and the
//! task's rule is to narrow (reject) rather than loosen (match "whatever Chrome
//! happens to collapse to for this one shape") when a kernel cannot be proved
//! byte-exact across a wider input class.
use sha2::{Digest, Sha256};

#[test]
fn smoothing_quality_draw_image_matches_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_image_smoothing_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/canvas-image-smoothing-chrome-control.mjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    let mut admitted_match = 0usize;
    let mut rejected = 0usize;
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let quality = case["quality"].as_str().unwrap();
        let destination_size = case["destinationSize"].as_u64().unwrap() as u32;
        let log = serde_json::Value::Array(vec![case["ops"][0].clone()]).to_string();
        let result = turbo_dom_raster::canvas_ops_rgba_draw_image(
            destination_size,
            destination_size,
            &log,
        );
        if quality == "low" {
            admitted_match += 1;
            let actual = result.unwrap_or_else(|error| panic!("case {id}: {error}"));
            let expected: Vec<u8> = case["rgba"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(actual, expected, "case {id}");
        } else {
            rejected += 1;
            assert!(
                matches!(result, Err(ref message) if message.contains("imageSmoothingQuality")),
                "case {id} must reject {quality}, got {result:?}",
            );
        }
    }
    // Four `low` rows admit byte-exact; the eight `medium` / `high` rows reject
    // with the typed unsupported-quality error so a later Chrome revision that
    // re-differentiates the kernels does not silently regress.
    assert_eq!(admitted_match, 4);
    assert_eq!(rejected, 8);
}
