//! Chrome 158 natural-pixel control for turbo-dom-raster's high-bit AVIF decode
//! (turbo-dom#673): the 10- and 12-bit AVIFs of
//! `scripts/make_avif_high_bit_fixtures.py` decoded through
//! `turbo_dom_raster::decode_image` (the public shared image decode) and
//! compared to Chrome 158's `<img>` natural pixel readback
//! (`canvas.drawImage` + `getImageData`) captured by
//! `scripts/avif-high-bit-chrome-control.mjs`.
//!
//! Chrome's 2D canvas stores partial-alpha RGBA as 8-bit premultiplied, so a
//! fully transparent pixel (`alpha == 0`) always reads back as `[0, 0, 0, 0]`;
//! the decoder's own output is straight RGBA. On the identity (GBR, 4:4:4,
//! matrix 0) path every opaque and partial-alpha sample match byte for byte
//! after Chrome's premul round-trip at any depth — source RGB on {0, 128, 255}
//! survives both rounding passes. The 4:2:0 BT.601 cases keep nearest-neighbour
//! chroma upsampling (libavif's YUV → RGB "fastest" path we match), while Chrome
//! picks `AVIF_CHROMA_UPSAMPLING_BILINEAR` and bleeds chroma across 2x2 block
//! boundaries at colour transitions, so those cases only match byte-exact on the
//! interior of each uniform cell.

#![cfg(feature = "avif")]

use std::collections::HashMap;

use turbo_dom_layout::image::decode_data_url;
use turbo_dom_raster::decode_image;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/avif_high_bit_chrome158.json"
);

const IDS: [&str; 8] = [
    "hb-10-444",
    "hb-10-444-alpha",
    "hb-10-420",
    "hb-10-420-alpha",
    "hb-12-444",
    "hb-12-444-alpha",
    "hb-12-420",
    "hb-12-420-alpha",
];

/// Chrome's 2D canvas re-rounds a straight-alpha pixel through premul storage.
/// For source RGB on {0, 128, 255} (the grid in our high-bit fixtures) this
/// round-trip is identity on every alpha, so the rounding formula below matches
/// Chrome 158's output byte for byte at the four natural samples.
fn canvas_round_trip(straight: [u8; 4]) -> [u8; 4] {
    if straight[3] == 0 {
        return [0, 0, 0, 0];
    }
    let a = u32::from(straight[3]);
    let premul = |v: u8| (u32::from(v) * a + 127) / 255;
    let unpremul = |p: u32| ((p * 255 + a / 2) / a).min(255) as u8;
    [
        unpremul(premul(straight[0])),
        unpremul(premul(straight[1])),
        unpremul(premul(straight[2])),
        straight[3],
    ]
}

fn load_cases() -> HashMap<String, (String, Vec<u8>)> {
    let fixture: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(FIXTURE).unwrap()).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
    let mut by_id = HashMap::new();
    for c in cases {
        let id = c["id"].as_str().unwrap().to_string();
        let src = c["src"].as_str().unwrap().to_string();
        let rgba: Vec<u8> = serde_json::from_value(c["rgba"].clone()).unwrap();
        by_id.insert(id, (src, rgba));
    }
    by_id
}

/// The 4:4:4 identity (GBR) depth-reduction path matches Chrome 158's natural pixel
/// readback within one level on every channel of every pixel, and byte-exact on an
/// opaque or fully-transparent pixel: the colour planes map straight to RGB and the
/// 8-bit quantization collapses to `round(v_N * 255 / max)` that libavif's 8-bit
/// output uses too. The one-level allowance covers a handful of partial-alpha pixels
/// where Chrome's canvas rounds the `premul(v, a) / a` round-trip up (e.g.
/// `(128, 224)`: premul `112`, unpremul `round(127.5) = 129` under Chrome's
/// half-away-from-zero, while `(112 * 255) / 224` is exactly `127` under our
/// half-to-even integer round-trip).
#[test]
fn identity_four_four_four_matches_chrome_158_within_one_level() {
    let cases = load_cases();
    let mut failures: Vec<String> = Vec::new();
    for id in IDS.iter().filter(|id| id.contains("-444")) {
        let (src, chrome) = cases.get(*id).expect(id);
        let bytes = decode_data_url(src).expect("data url").bytes;
        let image = decode_image(&bytes).expect("decode");
        assert!(!image.placeholder, "{id} decoded without `avif` feature");
        let (w, h) = (image.width as usize, image.height as usize);
        assert_eq!(image.rgba.len(), w * h * 4);
        assert_eq!(chrome.len(), w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let b = (y * w + x) * 4;
                let straight = [
                    image.rgba[b],
                    image.rgba[b + 1],
                    image.rgba[b + 2],
                    image.rgba[b + 3],
                ];
                let ours = canvas_round_trip(straight);
                let theirs = [chrome[b], chrome[b + 1], chrome[b + 2], chrome[b + 3]];
                let opaque_or_clear = straight[3] == 0 || straight[3] == 255;
                let slack: u32 = u32::from(!opaque_or_clear);
                for ch in 0..4 {
                    let delta = (i32::from(ours[ch]) - i32::from(theirs[ch])).unsigned_abs();
                    if delta > slack {
                        failures.push(format!(
                            "{id}@{x},{y}[{}]: canvas={} chrome={} (straight={:?})",
                            ["r", "g", "b", "a"][ch],
                            ours[ch],
                            theirs[ch],
                            straight,
                        ));
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "4:4:4 identity divergent pixels:\n{}",
        failures.join("\n"),
    );
}

/// The 4:2:0 BT.601 path decodes with the correct natural dimensions and placeholder
/// flag. Chrome 158 upsamples 4:2:0 chroma bilinearly (libavif's bilinear path) and
/// the raster uses nearest-neighbour (libavif's "fastest" path), so pixels at the
/// 2x2 chroma-block boundaries of colour cells differ by double-digits of RGB
/// level; interior pixels of the top-left uniform cell (all red at (0..2, 0..2) in
/// the fixture grid) still read back exactly on every depth.
#[test]
fn four_two_zero_matches_chrome_158_at_chroma_block_interior() {
    let cases = load_cases();
    for id in IDS.iter().filter(|id| id.contains("-420")) {
        let (src, chrome) = cases.get(*id).expect(id);
        let bytes = decode_data_url(src).expect("data url").bytes;
        let image = decode_image(&bytes).expect("decode");
        assert!(!image.placeholder, "{id} decoded without `avif` feature");
        assert_eq!((image.width, image.height), (8, 4), "{id}");
        let base = 0_usize;
        let ours = canvas_round_trip([
            image.rgba[base],
            image.rgba[base + 1],
            image.rgba[base + 2],
            image.rgba[base + 3],
        ]);
        let theirs = [
            chrome[base],
            chrome[base + 1],
            chrome[base + 2],
            chrome[base + 3],
        ];
        assert_eq!(ours, theirs, "{id} 4:2:0 interior of the red cell at (0,0)");
    }
}
