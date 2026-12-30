//! Chrome 158 parity for animated GIF decode (turbo-dom#673 animated-GIF
//! slice): byte-exact compositor assertion over every case recorded in
//! `tests/fixtures/gif_animated_chrome158.json`.
//!
//! Scope — admitted inputs:
//! - GIF89a multi-frame with the NETSCAPE 2.0 application extension for
//!   loop count (None = no block, Some(0) = infinite, Some(n) = finite).
//! - All four spec disposal methods (0 = unspecified, 1 = do not dispose,
//!   2 = restore to background, 3 = restore to previous), including
//!   sub-frame image descriptors where the method is observable.
//!
//! The decoder lives in `image_gif_anim`; the `test_support` feature
//! re-exports its data-URL and raw-bytes entry points for this test.
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use turbo_dom_browser_env::test_support;

#[test]
fn every_animated_gif_frame_composites_to_the_chrome_158_pixels() {
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/gif_animated_chrome158.json"
    ))
    .unwrap();
    assert_eq!(control["browser"], "Chrome/158.0.8127.88");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let cases = control["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 8, "slice is 8 cases");

    // Cover every dimension the slice admits.
    let ids: Vec<&str> = cases.iter().map(|c| c["id"].as_str().unwrap()).collect();
    for expected in [
        "two_frame_play_once",
        "five_frame_infinite",
        "loop_finite_one",
        "loop_finite_three",
        "dispose_unspecified",
        "dispose_keep",
        "dispose_background",
        "dispose_previous",
    ] {
        assert!(
            ids.contains(&expected),
            "fixture missing required case {expected}"
        );
    }

    for case in cases {
        let id = case["id"].as_str().unwrap();
        let bytes = STANDARD
            .decode(case["gifBase64"].as_str().unwrap())
            .expect("base64");
        let decoded = test_support::decode_gif_bytes(&bytes).unwrap_or_else(|e| panic!("{id}: {e}"));

        assert_eq!(
            decoded.width,
            case["width"].as_u64().unwrap() as u16,
            "{id}: width"
        );
        assert_eq!(
            decoded.height,
            case["height"].as_u64().unwrap() as u16,
            "{id}: height"
        );

        // loop_count mapping is also covered by the in-crate unit test, but
        // reassert here so the test-support surface stays honest for the
        // embedders that call decode_gif_bytes outside the fixture.
        let loop_json = &case["loopCount"];
        let expected_loop = if loop_json.is_null() {
            None
        } else {
            let n = loop_json.as_i64().unwrap();
            if n == -1 {
                Some(0u16)
            } else {
                Some(u16::try_from(n).unwrap())
            }
        };
        assert_eq!(decoded.loop_count, expected_loop, "{id}: loop_count");

        let chrome_frames = case["frames"].as_array().unwrap();
        assert_eq!(
            decoded.frames.len(),
            chrome_frames.len(),
            "{id}: frame count"
        );

        for (i, (got, want)) in decoded.frames.iter().zip(chrome_frames).enumerate() {
            assert_eq!(
                got.delay_cs,
                want["delayCs"].as_u64().unwrap() as u16,
                "{id} frame {i}: delay_cs"
            );
            assert_eq!(
                got.dispose,
                want["dispose"].as_u64().unwrap() as u8,
                "{id} frame {i}: dispose"
            );
            let want_rgba: Vec<u8> = want["chromeRgba"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect();
            assert_eq!(got.rgba, want_rgba, "{id} frame {i}: rgba");
        }
    }
}

#[test]
fn non_gif_data_url_is_unsupported() {
    assert_eq!(
        test_support::decode_gif_data_url("data:image/png;base64,iVBORw0K"),
        Err("unsupported")
    );
}

#[test]
fn the_smallest_two_frame_gif_round_trips_through_the_data_url_entrypoint() {
    let control: serde_json::Value = serde_json::from_str(include_str!(
        "fixtures/gif_animated_chrome158.json"
    ))
    .unwrap();
    let case = &control["cases"][0];
    let data_url = format!(
        "data:image/gif;base64,{}",
        case["gifBase64"].as_str().unwrap()
    );
    let decoded = test_support::decode_gif_data_url(&data_url).unwrap();
    assert_eq!(decoded.frames.len(), 2);
    assert_eq!(decoded.frames[0].delay_cs, 10);
    assert_eq!(decoded.frames[1].delay_cs, 20);
    assert_eq!(decoded.loop_count, None); // no NETSCAPE block
}
