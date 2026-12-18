//! Exact native full-paint/crop controls for the staged canonical window path.
use super::*;

fn fixture_options(fonts: &turbo_dom_layout::FontRegistry) -> ScreenshotOptions<'_> {
    ScreenshotOptions {
        fonts: Some(fonts),
        ..ScreenshotOptions::default()
    }
}

#[cfg(test)]
mod window_target_tests {
    use super::*;
    #[test]
    fn window_image_resample_captures_only_planned_source() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let source = tiny_skia::Pixmap::from_vec(
            vec![
                255, 0, 0, 255, 0, 128, 0, 128, 0, 0, 255, 255, 64, 64, 0, 64,
            ],
            tiny_skia::IntSize::from_wh(2, 2).unwrap(),
        )
        .unwrap();
        let images = [("test.png".into(), source.encode_png().unwrap())]
            .into_iter()
            .collect();
        for transform in ["none", "rotate(11deg)"] {
            let css = format!("body{{margin:0}}img{{position:absolute;left:31.25px;top:29.5px;width:900px;height:900px;transform:{transform}}}");
            let scene = PreparedScreenshot::new(
                "<img src='test.png'>",
                &css,
                Viewport {
                    width: 1024,
                    height: 1024,
                },
                &images,
                &fixture_options(&fonts),
            );
            let rect = crate::ScreenshotRect {
                x: 100.0,
                y: 100.0,
                width: 16.0,
                height: 16.0,
            };
            let expected = scene.region(rect).unwrap().unwrap();
            paint_png::IMAGE_ALLOCATION_WITNESS.with(|trace| trace.borrow_mut().clear());
            paint_png::IMAGE_PLAN_WITNESS.with(|trace| trace.borrow_mut().clear());
            let context = crate::shadow_layers::PaintContext {
                images: &scene.decoded,
                layers: &scene.shadow_layers,
                polygons: Some(&scene.polygon_styles),
            };
            let (raw, memory) = paint_png::window_pixels_with_stats_for_test(
                &scene.galley,
                scene.pixel_size().unwrap(),
                expected.bounds,
                scene.background,
                &context,
                1.0,
                &[],
            )
            .unwrap();
            let target =
                tiny_skia::Pixmap::from_vec(raw, tiny_skia::IntSize::from_wh(16, 16).unwrap())
                    .unwrap();
            assert_eq!(
                crate::region::copy_pixels(
                    &target,
                    crate::DevicePixelRect {
                        x: 0,
                        y: 0,
                        width: 16,
                        height: 16
                    }
                )
                .unwrap(),
                expected.image
            );
            let trace = paint_png::IMAGE_ALLOCATION_WITNESS.with(|trace| trace.borrow().clone());
            let plans = paint_png::IMAGE_PLAN_WITNESS.with(|trace| trace.borrow().clone());
            eprintln!("IMAGE-PLAN actual={plans:?}");
            assert_ne!(
                trace.as_slice(),
                &[] as &[paint_png::ImageAllocationWitness]
            );
            assert!(
                trace.iter().map(|row| row.2).sum::<usize>() <= 1600,
                "source capture must remain compact: {trace:?}"
            );
            assert!(memory.image_source_bytes <= 2 * 1600);
            assert!(memory.peak_bytes < 65536, "{memory:?}");
            eprintln!("IMAGE-SEAM transform={transform} output_bytes=1024 resample={trace:?}");
            if std::env::var_os("REGION_IMAGE_EXPECT_BOUNDED").is_some() {
                assert!(
                    trace[0].2 <= 65536,
                    "new resample allocation exceeds 64KiB ROI-work budget"
                );
            }
        }
    }

    #[test]
    fn own_box_culling_keeps_descendants_and_reports_unknown_geometry() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let html="<div class='outside'><b>promoted</b></div><div class='turn'>rotated</div><div class='shadow'></div>";
        let css="body{margin:0}.outside{position:absolute;left:200px;top:200px;width:20px;height:20px;background:red}b{position:fixed;left:10px;top:10px;font:13px serif}.turn{position:absolute;left:6px;top:8px;width:30px;height:20px;transform:rotate(7deg);background:#a037}.shadow{position:absolute;left:15px;top:20px;width:16px;height:9px;box-shadow:3px 4px 5px #0008;background:green}";
        let scene = PreparedScreenshot::new(
            html,
            css,
            Viewport {
                width: 320,
                height: 280,
            },
            &ImageAssets::new(),
            &fixture_options(&fonts),
        );
        let expected = scene
            .region(crate::ScreenshotRect {
                x: 0.0,
                y: 0.0,
                width: 64.0,
                height: 64.0,
            })
            .unwrap()
            .unwrap();
        let context = crate::shadow_layers::PaintContext {
            images: &scene.decoded,
            layers: &scene.shadow_layers,
            polygons: Some(&scene.polygon_styles),
        };
        let (raw, stats) = paint_png::window_pixels_with_stats_for_test(
            &scene.galley,
            scene.pixel_size().unwrap(),
            expected.bounds,
            scene.background,
            &context,
            1.0,
            &[],
        )
        .unwrap();
        let pm =
            tiny_skia::Pixmap::from_vec(raw, tiny_skia::IntSize::from_wh(64, 64).unwrap()).unwrap();
        assert_eq!(
            crate::region::copy_pixels(
                &pm,
                crate::DevicePixelRect {
                    x: 0,
                    y: 0,
                    width: 64,
                    height: 64
                }
            )
            .unwrap(),
            expected.image
        );
        assert!(stats.certified_own_boxes_skipped > 0);
        assert!(
            stats.unknown_non_box > 0 && stats.unknown_transform > 0 && stats.unknown_effects > 0,
            "{stats:?}"
        );
    }

    #[test]
    fn window_repeated_gradient_texture_is_sparse_and_exact() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let scene=PreparedScreenshot::new("<body style='margin:0'><div style='width:1024px;height:1024px;background-image:linear-gradient(red,blue);background-size:900px 900px'></div></body>","",Viewport{width:1024,height:1024},&ImageAssets::new(),&fixture_options(&fonts));
        let expected = scene
            .region(crate::ScreenshotRect {
                x: 100.0,
                y: 100.0,
                width: 16.0,
                height: 16.0,
            })
            .unwrap()
            .unwrap();
        paint_png::TEXTURE_ALLOCATION_WITNESS.with(|trace| trace.borrow_mut().clear());
        paint_png::TEXTURE_PLAN_WITNESS.with(|trace| trace.borrow_mut().clear());
        let context = crate::shadow_layers::PaintContext {
            images: &scene.decoded,
            layers: &scene.shadow_layers,
            polygons: Some(&scene.polygon_styles),
        };
        let raw = paint_png::window_pixels_for_test(
            &scene.galley,
            scene.pixel_size().unwrap(),
            expected.bounds,
            scene.background,
            &context,
            1.0,
            &[],
        )
        .unwrap();
        let pm =
            tiny_skia::Pixmap::from_vec(raw, tiny_skia::IntSize::from_wh(16, 16).unwrap()).unwrap();
        assert_eq!(
            crate::region::copy_pixels(
                &pm,
                crate::DevicePixelRect {
                    x: 0,
                    y: 0,
                    width: 16,
                    height: 16
                }
            )
            .unwrap(),
            expected.image
        );
        let trace = paint_png::TEXTURE_ALLOCATION_WITNESS.with(|trace| trace.borrow().clone());
        assert!(
            trace.is_empty(),
            "region path must not allocate a whole procedural texture: {trace:?}"
        );
        let plans = paint_png::TEXTURE_PLAN_WITNESS.with(|trace| trace.borrow().clone());
        eprintln!(
            "TEXTURE-SEAM source={trace:?},actualplans={plans:?},RepeatBilinear,output1024bytes"
        );
        if std::env::var_os("REGION_TEXTURE_EXPECT_BOUNDED").is_some() {
            assert!(
                trace.iter().map(|v| v.2).sum::<usize>() <= 65536,
                "new repeated texture allocation exceeds64KiBROIworkbudget"
            );
        }
    }

    #[test]
    fn window_minified_image_uses_sparse_addresses() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let mut source = tiny_skia::Pixmap::new(2, 2).unwrap();
        source.fill(tiny_skia::Color::from_rgba8(25, 130, 215, 255));
        let images = [("tiny.png".into(), source.encode_png().unwrap())]
            .into_iter()
            .collect();
        let scene=PreparedScreenshot::new("<img src='tiny.png'>","body{margin:0}img{position:absolute;left:31.25px;top:29.5px;width:900px;height:900px;transform:scale(.01)}",Viewport{width:1024,height:1024},&images,&fixture_options(&fonts));
        let expected = scene
            .region(crate::ScreenshotRect {
                x: 474.0,
                y: 473.0,
                width: 16.0,
                height: 16.0,
            })
            .unwrap()
            .unwrap();
        paint_png::IMAGE_ALLOCATION_WITNESS.with(|trace| trace.borrow_mut().clear());
        let context = crate::shadow_layers::PaintContext {
            images: &scene.decoded,
            layers: &scene.shadow_layers,
            polygons: Some(&scene.polygon_styles),
        };
        let (raw, memory) = paint_png::window_pixels_with_stats_for_test(
            &scene.galley,
            scene.pixel_size().unwrap(),
            expected.bounds,
            scene.background,
            &context,
            1.0,
            &[],
        )
        .unwrap();
        let pm =
            tiny_skia::Pixmap::from_vec(raw, tiny_skia::IntSize::from_wh(16, 16).unwrap()).unwrap();
        assert_eq!(
            crate::region::copy_pixels(
                &pm,
                crate::DevicePixelRect {
                    x: 0,
                    y: 0,
                    width: 16,
                    height: 16
                }
            )
            .unwrap(),
            expected.image
        );
        let trace = paint_png::IMAGE_ALLOCATION_WITNESS.with(|trace| trace.borrow().clone());
        eprintln!("MINIFICATION-SEAM source={trace:?},memory={memory:?}");
        assert_ne!(
            trace.as_slice(),
            &[] as &[paint_png::ImageAllocationWitness]
        );
        assert!(trace.iter().map(|row| row.2).sum::<usize>() <= 4096);
        assert!(memory.peak_bytes <= 65536, "{memory:?}");
        if std::env::var_os("REGION_MINIFICATION_EXPECT_BOUNDED").is_some() {
            assert!(
                memory.peak_bytes <= 65536,
                "minified source bounding capture exceeds64KiB despite9px image"
            );
        }
    }

    #[test]
    fn canonical_window_first_phase_matches_native_crop_exactly() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let markup = "<div class='outer'><div class='inner'>Rotated text</div><i></i></div>";
        let css = "body{margin:0;background:#fef} .outer{position:absolute;left:19.25px;top:11.5px;width:91px;height:68px;opacity:.73;overflow:hidden;border-radius:17px;background:linear-gradient(37deg,#f003,#02d)}.inner{transform:rotate(13deg);width:120px;height:40px;border:7px solid #a87b;font-size:17px;background:#a3a7}i{display:block;margin-top:2px;width:77px;height:20px;background:#3307;box-shadow:inset 2px 3px 4px #2f48}";
        let mut options = fixture_options(&fonts);
        options.omit_background = true;
        for scale in [1.0, 1.25, 2.0] {
            options.device_scale = scale;
            let scene = PreparedScreenshot::new(
                markup,
                css,
                Viewport {
                    width: 150,
                    height: 110,
                },
                &ImageAssets::new(),
                &options,
            );
            let context = crate::shadow_layers::PaintContext {
                images: &scene.decoded,
                layers: &scene.shadow_layers,
                polygons: Some(&scene.polygon_styles),
            };
            for rect in [
                crate::ScreenshotRect {
                    x: 0.0,
                    y: 0.0,
                    width: 149.0,
                    height: 109.0,
                },
                crate::ScreenshotRect {
                    x: 23.5,
                    y: 17.25,
                    width: 31.5,
                    height: 27.75,
                },
            ] {
                let expected = scene.region(rect).unwrap().unwrap();
                let bytes = paint_png::window_pixels_for_test(
                    &scene.galley,
                    scene.pixel_size().unwrap(),
                    expected.bounds,
                    scene.background,
                    &context,
                    scale,
                    &[],
                )
                .unwrap();
                let pixels = tiny_skia::Pixmap::from_vec(
                    bytes,
                    tiny_skia::IntSize::from_wh(expected.bounds.width, expected.bounds.height)
                        .unwrap(),
                )
                .unwrap();
                let actual = crate::region::copy_pixels(
                    &pixels,
                    crate::DevicePixelRect {
                        x: 0,
                        y: 0,
                        width: expected.bounds.width,
                        height: expected.bounds.height,
                    },
                )
                .unwrap();
                assert!(
                    actual == expected.image,
                    "scale {scale}, rect {rect:?}, first {:?}",
                    actual
                        .rgba()
                        .iter()
                        .zip(expected.image.rgba())
                        .position(|(a, b)| a != b)
                );
            }
        }
    }
}

#[cfg(test)]
mod window_corpus_tests {
    use super::*;
    use crate::{CanvasContent, CanvasContents, ScreenshotMask, ScreenshotRect};
    fn rect(x: f32, y: f32, width: f32, height: f32) -> ScreenshotRect {
        ScreenshotRect {
            x,
            y,
            width,
            height,
        }
    }
    fn assert_crop(scene: &PreparedScreenshot, area: ScreenshotRect) {
        let expected = scene.region(area).unwrap().unwrap();
        let direct = scene.paint_region(area).unwrap().unwrap();
        assert_eq!(direct.region.image, expected.image);
        assert_eq!(direct.region.bounds, expected.bounds);
        assert_eq!(
            direct.allocations.output_bytes,
            u64::from(expected.bounds.width) * u64::from(expected.bounds.height) * 4
        );
        assert_eq!(direct.work.paint_calls, 1);
        let context = crate::shadow_layers::PaintContext {
            images: &scene.decoded,
            layers: &scene.shadow_layers,
            polygons: Some(&scene.polygon_styles),
        };
        let raw = paint_png::window_pixels_for_test(
            &scene.galley,
            scene.pixel_size().unwrap(),
            expected.bounds,
            scene.background,
            &context,
            scene.scale,
            &scene.masks,
        )
        .unwrap();
        let target = tiny_skia::Pixmap::from_vec(
            raw,
            tiny_skia::IntSize::from_wh(expected.bounds.width, expected.bounds.height).unwrap(),
        )
        .unwrap();
        let actual = crate::region::copy_pixels(
            &target,
            crate::DevicePixelRect {
                x: 0,
                y: 0,
                width: expected.bounds.width,
                height: expected.bounds.height,
            },
        )
        .unwrap();
        assert!(
            actual == expected.image,
            "bounds {:?}, first {:?}",
            expected.bounds,
            actual
                .rgba()
                .iter()
                .zip(expected.image.rgba())
                .position(|(a, b)| a != b)
        );
    }
    #[test]
    fn native_crop_equality_preserves_complete_schedule_and_resources() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let bitmap =
            tiny_skia::Pixmap::from_vec(vec![255; 16], tiny_skia::IntSize::from_wh(2, 2).unwrap())
                .unwrap();
        let mut images = ImageAssets::new();
        images.insert("asset.png".into(), bitmap.encode_png().unwrap());
        let mut canvases = CanvasContents::new();
        canvases.insert(
            0,
            CanvasContent::Rgba {
                width: 2,
                height: 2,
                pixels: vec![
                    255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 255, 255, 0, 255,
                ],
            },
        );
        let masks = [ScreenshotMask {
            rect: rect(40.25, 24.5, 12.75, 28.5),
            color: [224, 16, 160, 129],
        }];
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let mut options = fixture_options(&fonts);
            options.device_scale = scale;
            options.omit_background = true;
            options.canvases = Some(&canvases);
            options.masks = &masks;
            let scene = PreparedScreenshot::new(
                include_str!("../tests/fixtures/region_window_phase.html"),
                "",
                Viewport {
                    width: 200,
                    height: 140,
                },
                &images,
                &options,
            );
            for area in [
                rect(17.25, 12.5, 94.5, 75.25),
                rect(47.25, 30.75, 23.5, 32.0),
                rect(-4.0, -2.0, 90.0, 70.0),
            ] {
                assert_crop(&scene, area);
            }
        }
    }

    #[test]
    fn large_device_origin_fractional_scale_preserves_antialiasing_phase() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let html = "<style>body{margin:0}.box{position:absolute;left:4.125px;top:16000.375px;width:30.5px;height:29.25px;background:#e735;border:1.25px solid #12c9;transform:rotate(9deg);box-shadow:2px -3px 4px #6819}.text{position:absolute;left:2.25px;top:16006.5px;font:italic 13px serif}</style><div class=box></div><div class=text>fjQ</div>";
        for scale in [1.0, 1.1, 1.25] {
            let mut options = fixture_options(&fonts);
            options.device_scale = scale;
            options.omit_background = true;
            let scene = PreparedScreenshot::new(
                html,
                "",
                Viewport {
                    width: 48,
                    height: 16064,
                },
                &ImageAssets::new(),
                &options,
            );
            assert_crop(&scene, rect(5.125, 16003.25, 22.5, 27.5));
        }
    }

    #[test]
    fn texture_quality_and_shadow_sampling_do_not_change_with_destination_area() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let html = "<style>body{margin:0}.tile{width:110px;height:85px;background:repeating-linear-gradient(25deg,red 0px,blue 3px,red 7px);background-size:12.5px 11.25px}.shadow{position:absolute;left:22px;top:18px;width:40px;height:35px;transform:rotate(13deg);box-shadow:8px 5px 7px #0239;background:#cca7}</style><div class=tile></div><div class=shadow></div>";
        for scale in [1.0, 1.25, 2.0] {
            let mut options = fixture_options(&fonts);
            options.device_scale = scale;
            let scene = PreparedScreenshot::new(
                html,
                "",
                Viewport {
                    width: 128,
                    height: 96,
                },
                &ImageAssets::new(),
                &options,
            );
            for area in [rect(14.25, 16.75, 3.0, 4.0), rect(21.25, 20.75, 20.0, 18.0)] {
                assert_crop(&scene, area);
            }
        }
    }

    #[test]
    fn narrow_fractional_border_crop_retains_native_identity_path() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let scene = PreparedScreenshot::new(
        "<body style='margin:0'><div style='position:absolute;left:20.25px;top:4.25px;width:14.5px;height:13.5px;border-left:1.25px solid #ff0000;border-right:0.75px solid #0000ff'>",
        "", Viewport { width: 64, height: 32 }, &ImageAssets::new(), &fixture_options(&fonts),
    );
        assert_crop(&scene, rect(17.0, 2.0, 24.0, 23.0));
    }

    #[test]
    fn primitive_phase_discriminators() {
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        for css in [
            "background:red",
            "background:linear-gradient(23deg,red,blue)",
            "background:#f338;border-radius:5px",
            "background:#f338;transform:rotate(9deg)",
            "box-shadow:3px 2px 5px #1328;transform:rotate(9deg)",
            "font:italic 13px serif",
        ] {
            let html = format!("<body style='margin:0'><div style='position:absolute;left:12.25px;top:8.375px;width:30.5px;height:29.25px;{css}'>fjQ</div>");
            let scene = PreparedScreenshot::new(
                &html,
                "",
                Viewport {
                    width: 64,
                    height: 48,
                },
                &ImageAssets::new(),
                &fixture_options(&fonts),
            );
            eprintln!("primitive={css}");
            assert_crop(&scene, rect(5.0, 4.0, 37.0, 31.0));
        }
    }
}

#[test]
fn public_sparse_region_reports_actual_source_and_output_work() {
    let fonts = turbo_dom_layout::test_support::fixture_fonts();
    let cases=[
        ("<div></div>","body{margin:0}div{width:1024px;height:1024px;background-image:linear-gradient(31deg,red,blue);background-size:900px 900px}",(100.,100.)),
        ("<div></div>","body{margin:0}div{width:1024px;height:1024px;background-image:linear-gradient(31deg,red,blue);background-size:900px 900px}",(895.,895.)),
        ("<div></div>","body{margin:0}div{position:absolute;left:100px;top:100px;width:900px;height:900px;border-radius:33px;box-shadow:3px 4px 9px #4359;background:green}",(96.,96.)),
    ];
    for (i, (html, css, (x, y))) in cases.into_iter().enumerate() {
        let scene = PreparedScreenshot::new(
            html,
            css,
            Viewport {
                width: 1024,
                height: 1024,
            },
            &ImageAssets::new(),
            &fixture_options(&fonts),
        );
        let rect = crate::ScreenshotRect {
            x,
            y,
            width: 16.,
            height: 16.,
        };
        let reference = scene.region(rect).unwrap().unwrap();
        let actual = scene.paint_region(rect).unwrap().unwrap();
        assert_eq!(actual.region.image, reference.image);
        assert_eq!(actual.allocations.output_bytes, 1024);
        assert_eq!(actual.allocations.returned_bytes, 1024);
        assert_eq!(actual.work.copied_bytes, 1024);
        assert_eq!(actual.work.full_context_capture_calls, 0);
        assert!(actual.allocations.source_requested_pixels > 0);
        assert!(actual.allocations.image_source_bytes < 65536);
        assert!(
            actual.allocations.peak_bytes < 65536,
            "{:?}",
            actual.allocations
        );
        eprintln!(
            "PUBLIC-REGION-SOURCE {i} {:?} {:?}",
            actual.allocations, actual.work
        );
    }
}
