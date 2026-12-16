//! Chrome 158 small readback conversion across every byte channel and alpha.
use sha2::{Digest, Sha256};

fn pattern(width: u32, rgba: &[u8]) -> serde_json::Value {
    serde_json::json!({"__canvasPattern":{"width":width,"height":1,"rgba":rgba,"repetition":"repeat","transform":[1,0,0,1,0,0],"smoothing":false}})
}

#[test]
fn all_small_pattern_channel_alpha_readbacks_match_chrome158() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_small_readback_chrome158.json"
    ))
    .unwrap();
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(include_bytes!(
                "../scripts/canvas-pattern-small-readback-chrome.cjs"
            ))
        ),
        fixture["probeSha256"]
    );
    assert_eq!(fixture["browser"], "158.0.8127.88");
    assert_eq!(fixture["result"]["rows"].as_array().unwrap().len(), 256);
    for row in fixture["result"]["rows"].as_array().unwrap() {
        let alpha = row[0].as_u64().unwrap() as u8;
        let mut rgba = Vec::new();
        for x in 0..256u32 {
            rgba.extend_from_slice(&[x as u8, ((x * 17) % 256) as u8, (255 - x) as u8, alpha]);
        }
        let ops =
            serde_json::json!([["fillRect", [0, 0, 256, 1], pattern(256, &rgba)]]).to_string();
        let pixels = turbo_dom_raster::canvas_ops_rgba(256, 1, &ops).unwrap();
        let hash = pixels.iter().fold(2_166_136_261_u32, |hash, byte| {
            (hash ^ u32::from(*byte)).wrapping_mul(16_777_619)
        });
        assert_eq!(serde_json::json!(hash), row[1], "alpha {alpha}");
    }
    for row in fixture["result"]["boundaries"].as_array().unwrap() {
        let w = row[0].as_u64().unwrap() as u32;
        let h = row[1].as_u64().unwrap() as u32;
        let ops = serde_json::json!([["fillRect", [0, 0, w, h], pattern(1, &[24, 24, 24, 6])]])
            .to_string();
        if u64::from(w) * u64::from(h) < 4096 {
            let expected: Vec<u8> = serde_json::from_value(row[2].clone()).unwrap();
            let pixels = turbo_dom_raster::canvas_ops_rgba(w, h, &ops).unwrap();
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| p.as_slice() == expected),
                "{w}x{h}"
            );
        } else {
            assert!(turbo_dom_raster::canvas_ops_rgba(w, h, &ops)
                .unwrap_err()
                .contains("readback half tie"));
        }
    }
}

#[test]
fn large_power_of_two_alpha_readbacks_match_chrome_histories() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/canvas_pattern_small_readback_chrome158.json"
    ))
    .unwrap();
    let rows = fixture["result"]["powerRows"].as_array().unwrap();
    assert_eq!(rows.len(), 96);
    for row in rows {
        let alpha = row[0].as_u64().unwrap() as u8;
        let history = row[1].as_str().unwrap();
        let height = row[2].as_u64().unwrap() as u32;
        let mid = height / 2;
        let mut rgba = Vec::new();
        for x in 0..256u32 {
            rgba.extend_from_slice(&[x as u8, ((x * 17) % 256) as u8, (255 - x) as u8, alpha]);
        }
        let paint = pattern(256, &rgba);
        let ops = match history {
            "clear" => serde_json::json!([
                ["fillRect", [0, 0, 256, height], "#123456"],
                ["clearRect", [0, 0, 256, height]],
                ["fillRect", [0, 0, 256, height], paint]
            ]),
            "regions" => serde_json::json!([
                ["fillRect", [0, 0, 256, mid], paint],
                ["fillRect", [0, mid, 256, height - mid], paint]
            ]),
            "saveRestore" => serde_json::json!([
                ["save", []],
                ["translate", [256, 0]],
                ["fillRect", [-256, 0, 256, height], paint],
                ["restore", []]
            ]),
            "direct" => serde_json::json!([["fillRect", [0, 0, 256, height], paint]]),
            _ => panic!("unknown history"),
        }
        .to_string();
        let pixels = turbo_dom_raster::canvas_ops_rgba(256, height, &ops).unwrap();
        let hash = pixels.iter().fold(2_166_136_261_u32, |hash, byte| {
            (hash ^ u32::from(*byte)).wrapping_mul(16_777_619)
        });
        assert_eq!(serde_json::json!(hash), row[3], "alpha {alpha}, {history}");
    }
}
