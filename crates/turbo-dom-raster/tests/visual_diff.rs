use turbo_dom_raster::{
    compare_prepared_screenshots, compare_screenshots_with_options, DecodedScreenshot,
    DevicePixelRect, DiffCapture, DiffOptions, ImageAssets, PreparedScreenshot, ScreenshotOptions,
    ScreenshotRect, TransparentRgb, Viewport,
};

#[test]
fn masked_pixels_are_excluded_from_exact_denominators_and_overflow_is_clipped() {
    let a = DecodedScreenshot::new(2, 1, vec![0; 8]).unwrap();
    let b = DecodedScreenshot::new(2, 1, vec![10; 8]).unwrap();
    let masks = [DevicePixelRect {
        x: 1,
        y: 0,
        width: u32::MAX,
        height: u32::MAX,
    }];
    let options = DiffOptions {
        transparent_rgb: TransparentRgb::Compare,
        masks: &masks,
    };
    let diff = compare_screenshots_with_options(&a, &b, &options).unwrap();
    assert_eq!(diff.compared_pixels, 1);
    assert_eq!(diff.changed_pixels, 1);
    assert_eq!(diff.changed_ratio, 1.0);
    assert_eq!(diff.mean_channel_difference, 10.0);
    assert_eq!(
        diff.changed_bounds,
        Some(DevicePixelRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1
        })
    );
    assert_eq!(diff.image.rgba(), &[10, 10, 10, 255, 0, 0, 0, 255]);
    let masks = [DevicePixelRect {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    }];
    let options = DiffOptions {
        masks: &masks,
        ..options
    };
    let diff = compare_screenshots_with_options(&a, &b, &options).unwrap();
    assert_eq!((diff.compared_pixels, diff.changed_pixels), (0, 0));
    assert_eq!(
        (diff.changed_ratio, diff.mean_channel_difference),
        (0.0, 0.0)
    );
    assert_eq!(diff.changed_bounds, None);
}

fn scene(html: &str, width: u32) -> PreparedScreenshot {
    PreparedScreenshot::new(
        html,
        "",
        Viewport { width, height: 4 },
        &ImageAssets::new(),
        &ScreenshotOptions::default(),
    )
}

#[test]
fn prepared_diff_owns_both_images_detects_movement_and_retains_page_origins() {
    let a = scene(
        "<body style='margin:0'><div style='width:1px;height:1px;background:red'></div>",
        4,
    );
    let b = scene("<body style='margin:0'><div style='margin-left:1px;width:1px;height:1px;background:red'></div>", 4);
    let options = DiffOptions {
        transparent_rgb: TransparentRgb::Compare,
        masks: &[],
    };
    let diff = compare_prepared_screenshots(&a, &b, DiffCapture::Canvas, &options).unwrap();
    assert_eq!(diff.diff.changed_pixels, 2);
    assert_eq!(
        diff.diff.changed_bounds,
        Some(DevicePixelRect {
            x: 0,
            y: 0,
            width: 2,
            height: 1
        })
    );
    assert_ne!(diff.before, diff.after);
    let rect = ScreenshotRect {
        x: 1.0,
        y: 0.0,
        width: 2.0,
        height: 2.0,
    };
    let diff = compare_prepared_screenshots(&a, &b, DiffCapture::Region(rect), &options).unwrap();
    assert_eq!(
        diff.before_bounds,
        Some(DevicePixelRect {
            x: 1,
            y: 0,
            width: 2,
            height: 2
        })
    );
    assert_eq!(diff.diff.changed_pixels, 1);
    assert_eq!(
        diff.diff.changed_bounds,
        Some(DevicePixelRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1
        })
    );
    assert_eq!(
        compare_prepared_screenshots(&a, &a, DiffCapture::Canvas, &options)
            .unwrap()
            .diff
            .changed_pixels,
        0
    );
    assert!(
        compare_prepared_screenshots(&a, &scene("", 3), DiffCapture::Canvas, &options).is_err()
    );
    let outside = ScreenshotRect { x: 9.0, ..rect };
    let empty =
        compare_prepared_screenshots(&a, &b, DiffCapture::Region(outside), &options).unwrap();
    assert_eq!(empty.before_bounds, None);
    assert_eq!(empty.diff.compared_pixels, 0);
    assert!(a.svg_region(rect).unwrap_err().contains("unsupported"));
}

#[test]
fn overlapping_empty_and_outside_masks_form_one_clipped_exclusion_union() {
    let a = DecodedScreenshot::new(3, 1, vec![0; 12]).unwrap();
    let b = DecodedScreenshot::new(3, 1, vec![1; 12]).unwrap();
    let masks = [
        DevicePixelRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        DevicePixelRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        DevicePixelRect {
            x: 1,
            y: 0,
            width: 0,
            height: 1,
        },
        DevicePixelRect {
            x: u32::MAX,
            y: u32::MAX,
            width: u32::MAX,
            height: u32::MAX,
        },
    ];
    let result = compare_screenshots_with_options(
        &a,
        &b,
        &DiffOptions {
            transparent_rgb: TransparentRgb::Compare,
            masks: &masks,
        },
    )
    .unwrap();
    assert_eq!(result.compared_pixels, 2);
    assert_eq!(result.changed_pixels, 2);
    assert_eq!(result.changed_ratio, 1.0);
    assert_eq!(result.mean_channel_difference, 1.0);
}
