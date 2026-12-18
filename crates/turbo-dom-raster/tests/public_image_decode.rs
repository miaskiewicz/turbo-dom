use turbo_dom_raster::decode_image;

#[test]
fn public_decoder_returns_pixels_and_rejects_non_images() {
    let bytes = include_bytes!("fixtures/component_scene/light-relative-full.png");
    let image = decode_image(bytes).expect("fixture decodes");
    assert!(image.width > 0 && image.height > 0);
    assert_eq!(
        image.rgba.len(),
        image.width as usize * image.height as usize * 4
    );
    assert!(!image.placeholder);
    assert!(decode_image(b"not an image").is_none());
}
