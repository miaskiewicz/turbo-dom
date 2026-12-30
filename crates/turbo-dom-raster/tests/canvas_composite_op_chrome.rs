//! Admits the 27 values of `ctx.globalCompositeOperation` byte-exact
//! with Chrome 158's Skia composite path (turbo-dom#672). Every row in
//! the pinned Chrome 158 fixture is one op; its three columns cover the
//! opaque-over-opaque, opaque-over-transparent and transparent-over-opaque
//! overlaps — each pixel's `src.a` or `dst.a` is `0` or `255`, so the
//! Skia premul round is identity and the pure composite matches Chrome
//! byte-for-byte.

use sha2::{Digest, Sha256};
use turbo_dom_raster::skia_lowp_for_internal_probes::Rgba8;
use turbo_dom_raster::paint_canvas_composite::{composite, CompositeOp};

#[test]
fn composite_ops_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_composite_op_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../../../scripts/canvas-composite-op-chrome-control.mjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    let rows = fixture["cases"].as_array().unwrap();
    // 26 canvas-spec ops. `plus-lighter` is CSS Compositing 2 only; the
    // WHATWG canvas setter drops it, so the pure `PlusLighter` enum
    // variant has unit coverage but no canvas fixture to pin against.
    assert_eq!(rows.len(), 26);
    for row in rows {
        let op_name = row["op"].as_str().unwrap();
        let op = CompositeOp::from_css(op_name).unwrap_or_else(|| panic!("op {op_name}"));
        let pairs = row["pairs"].as_array().unwrap();
        let rgba = row["rgba"].as_array().unwrap();
        assert_eq!(rgba.len(), pairs.len() * 4);
        for (i, pair) in pairs.iter().enumerate() {
            let src = pixel(&pair["src"]);
            let dst = pixel(&pair["dst"]);
            let want = [
                byte(rgba, i * 4),
                byte(rgba, i * 4 + 1),
                byte(rgba, i * 4 + 2),
                byte(rgba, i * 4 + 3),
            ];
            let got = composite(src, dst, op).clamp_to_bytes();
            assert_eq!(
                got, want,
                "op {op_name} pair {i} src={:?} dst={:?}",
                pair["src"], pair["dst"]
            );
        }
    }
}

fn pixel(v: &serde_json::Value) -> Rgba8 {
    let a = v.as_array().unwrap();
    Rgba8::new(byte(a, 0), byte(a, 1), byte(a, 2), byte(a, 3))
}

fn byte(v: &[serde_json::Value], i: usize) -> u8 {
    u8::try_from(v[i].as_u64().unwrap()).unwrap()
}
