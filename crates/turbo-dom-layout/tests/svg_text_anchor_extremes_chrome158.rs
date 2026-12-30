//! Chrome 158 parity for `LayoutSnapshot::svg_text_anchor_rect` — the
//! `<text>` bounding rectangle accounting for `text-anchor`
//! (start / middle / end), per-character `x` and `y` lists, and
//! `textLength` paired with `lengthAdjust` (`spacing` /
//! `spacingAndGlyphs`) ([miaskiewicz/turbo-dom#667]). The companion
//! probe `scripts/svg-text-anchor-extremes-chrome-control.mjs` captures
//! Chrome's `getBBox()` for 16 reviewed cases under the pinned
//! Liberation Serif web font; this test loads the same bytes and
//! compares each case within 1/64 px absolute (Chrome's own `LayoutUnit`
//! grain).
//!
//! [miaskiewicz/turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use turbo_dom_layout::layout_snapshot::Rect;
use turbo_dom_layout::live::svg_text_anchor::{
    compute_text_anchor_rect, TextAnchor, TextAnchorInput,
};
use turbo_dom_layout::{FontFace, FontRegistry};

const CERTIFIED_FONT: &[u8] = include_bytes!(
    "../assets/fonts/liberation-serif/LiberationSerif-Regular.ttf"
);

const TOLERANCE: f32 = 1.0 / 64.0;

fn certified_face(fonts: &FontRegistry) -> &FontFace {
    fonts
        .select(&["probe"], 400, false)
        .expect("certified probe face")
}

fn parse_number_list(raw: &str) -> Vec<f32> {
    raw.split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .map(|t| t.parse::<f32>().expect("numeric list entry"))
        .collect()
}

fn parse_anchor(raw: &str) -> TextAnchor {
    match raw {
        "start" => TextAnchor::Start,
        "middle" => TextAnchor::Middle,
        "end" => TextAnchor::End,
        other => panic!("unexpected text-anchor: {other}"),
    }
}

fn assert_rect_close(name: &str, got: Rect, want: [f32; 4]) {
    let [wx, wy, ww, wh] = want;
    for (label, got_v, want_v) in [
        ("x", got.x, wx),
        ("y", got.y, wy),
        ("width", got.width, ww),
        ("height", got.height, wh),
    ] {
        let diff = (got_v - want_v).abs();
        assert!(
            diff <= TOLERANCE,
            "case `{name}` {label} got {got_v}, want {want_v}, diff {diff}",
        );
    }
}

#[test]
fn chrome_158_svg_text_anchor_fixture_matches() {
    let raw = include_str!("fixtures/svg_text_anchor_extremes_chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).expect("fixture parses");
    let cases = fixture["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 16, "expected 16 Chrome 158 cases");

    let mut fonts = FontRegistry::new();
    fonts.add(
        FontFace::from_web_font_bytes(CERTIFIED_FONT.to_vec(), "probe", 400, false)
            .expect("probe face parses")
            .with_certified_svg_text_metrics(),
    );
    let face = certified_face(&fonts);

    for case in cases {
        let name = case["name"].as_str().expect("case name");
        let text = case["text"].as_str().expect("text");
        let font_size = case["fontSize"].as_f64().expect("fontSize") as f32;
        let anchor = parse_anchor(case["anchor"].as_str().expect("anchor"));
        let x_list = parse_number_list(case["x"].as_str().expect("x"));
        let y_list = parse_number_list(case["y"].as_str().expect("y"));
        let text_length = case["textLength"].as_f64().map(|v| v as f32);
        let length_adjust_glyphs =
            matches!(case["lengthAdjust"].as_str(), Some("spacingAndGlyphs"));
        let bbox_arr = case["bbox"].as_array().expect("bbox");
        let want = [
            bbox_arr[0].as_f64().expect("bbox x") as f32,
            bbox_arr[1].as_f64().expect("bbox y") as f32,
            bbox_arr[2].as_f64().expect("bbox w") as f32,
            bbox_arr[3].as_f64().expect("bbox h") as f32,
        ];
        let input = TextAnchorInput {
            text,
            font_size,
            face,
            x: Some(&x_list),
            y: Some(&y_list),
            text_length,
            length_adjust_glyphs,
            anchor,
        };
        let got = compute_text_anchor_rect(&input)
            .unwrap_or_else(|| panic!("case `{name}` declined"));
        assert_rect_close(name, got, want);
    }
}
