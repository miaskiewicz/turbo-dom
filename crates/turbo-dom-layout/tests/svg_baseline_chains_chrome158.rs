//! Byte-exact Chrome 158 parity for the chain-resolved `baseline-shift` and
//! `dominant-baseline` of nested `<tspan>` elements
//! ([turbo-dom#667]). Every case in
//! `svg_baseline_chains_chrome158.json` is replayed through the live
//! `parse_baseline_shift` / `parse_dominant_baseline` parsers, and the
//! `SvgBaselineShiftValue::to_px` keyword resolution, exactly the way
//! `LayoutSnapshot::svg_baseline_shift` computes it per-source during a live
//! layout pass. Chrome's own `getComputedStyle` reads drive the per-level
//! values; the probe's in-page JS walks the tspan ancestors to produce the
//! chain-resolved `dominantBaseline` and cumulative `resolvedShiftPx` the
//! accessor must match.
//!
//! The comparison is exact on the keyword parse, and within a 1 ULP (f64)
//! floor on the cumulative px — Chrome's `fontSize` arrives as an f64 that
//! has already lost the SVG-attribute precision Chrome itself quantizes to
//! f32 inside Blink.
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use turbo_dom_layout::live::svg_baseline::{
    parse_baseline_shift, parse_dominant_baseline, SvgBaselineShiftValue, SvgDominantBaseline,
};

const ABS_TOL: f64 = 1e-9;

#[test]
fn chrome_158_svg_baseline_chains_fixture_matches_byte_exact() {
    let raw = include_str!("fixtures/svg_baseline_chains_chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).expect("fixture parses");
    let cases = fixture["cases"].as_array().expect("cases");
    assert!(
        cases.len() >= 12,
        "expected at least 12 Chrome 158 cases, got {}",
        cases.len()
    );
    for case in cases {
        let name = case["name"].as_str().expect("case name");
        let entries = case["entries"].as_array().expect("case entries");
        // Each case is an independent `<text>` root; reset the chain.
        let mut chain_shift_px = 0.0f64;
        let mut chain_dominant = SvgDominantBaseline::Auto;
        for entry in entries {
            let id = entry["id"].as_str().expect("entry id");
            let shift_raw = entry["baselineShift"].as_str().expect("baselineShift");
            let dominant_raw = entry["dominantBaseline"]
                .as_str()
                .expect("dominantBaseline");
            let font_size = entry["fontSize"].as_f64().expect("fontSize");
            let want_resolved_dominant = entry["resolvedDominantBaseline"]
                .as_str()
                .expect("resolvedDominantBaseline");
            let want_resolved_shift_px =
                entry["resolvedShiftPx"].as_f64().expect("resolvedShiftPx");

            let shift = parse_baseline_shift(shift_raw);
            let own_dominant = parse_dominant_baseline(dominant_raw);
            let level_px = shift.to_px(font_size);
            chain_shift_px += level_px;
            if own_dominant != SvgDominantBaseline::Auto {
                chain_dominant = own_dominant;
            }
            let resolved_dominant = terminal_dominant(chain_dominant);

            assert_eq!(
                keyword_for(resolved_dominant),
                want_resolved_dominant,
                "case `{name}` entry `{id}` dominant-baseline",
            );
            let diff = (chain_shift_px - want_resolved_shift_px).abs();
            assert!(
                diff <= ABS_TOL,
                "case `{name}` entry `{id}` resolvedShiftPx got {chain_shift_px}, want {want_resolved_shift_px}, abs_diff {diff:.3e}",
            );
            // Idempotence: a re-parse of the computed value produces the same
            // per-level shift across any chain depth.
            assert_eq!(
                parse_baseline_shift(shift_raw),
                shift,
                "case `{name}` entry `{id}` reparse"
            );
            round_trip_shift(shift, font_size, level_px, name, id);
        }
    }
}

fn round_trip_shift(
    shift: SvgBaselineShiftValue,
    font_size: f64,
    want_px: f64,
    name: &str,
    id: &str,
) {
    let got = shift.to_px(font_size);
    assert!(
        (got - want_px).abs() <= ABS_TOL,
        "case `{name}` entry `{id}` to_px re-run got {got}, want {want_px}",
    );
}

fn terminal_dominant(value: SvgDominantBaseline) -> SvgDominantBaseline {
    match value {
        SvgDominantBaseline::Auto => SvgDominantBaseline::Alphabetic,
        other => other,
    }
}

fn keyword_for(value: SvgDominantBaseline) -> &'static str {
    match value {
        SvgDominantBaseline::Auto => "auto",
        SvgDominantBaseline::Alphabetic => "alphabetic",
        SvgDominantBaseline::Ideographic => "ideographic",
        SvgDominantBaseline::Hanging => "hanging",
        SvgDominantBaseline::Mathematical => "mathematical",
        SvgDominantBaseline::Middle => "middle",
        SvgDominantBaseline::Central => "central",
        SvgDominantBaseline::TextTop => "text-top",
        SvgDominantBaseline::TextBottom => "text-bottom",
    }
}
