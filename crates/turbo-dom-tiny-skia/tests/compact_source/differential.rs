//! Offline exact differential harness. Full-size Pixmaps are confined to the stock oracle.
#[cfg(test)]
mod tests {
    struct Case {
        destination: (u32, u32),
        source: (u32, u32),
        placement: (i32, i32),
        window: (i32, i32, u32, u32),
    }

    fn crop(pixels: &stock::Pixmap, r: window::IntRect) -> Vec<u8> {
        let mut bytes = Vec::new();
        for y in r.y() as u32..r.y() as u32 + r.height() {
            let start = (y * pixels.width() + r.x() as u32) as usize * 4;
            bytes.extend_from_slice(&pixels.data()[start..start + r.width() as usize * 4]);
        }
        bytes
    }

    fn source(size: (u32, u32), alpha: u8) -> stock::Pixmap {
        let mut pixels = stock::Pixmap::new(size.0, size.1).unwrap();
        for (i, p) in pixels.pixels_mut().iter_mut().enumerate() {
            // A real transparent hole distinguishes captured clear from missing.
            let a = if i % 11 == 0 { 0 } else { alpha };
            *p = stock::Color::from_rgba8(
                (i.wrapping_mul(17) % 256) as u8,
                (i.wrapping_mul(37) % 256) as u8,
                (i.wrapping_mul(71) % 256) as u8,
                a,
            )
            .premultiply()
            .to_color_u8();
        }
        pixels
    }

    fn compare(case: &Case, opacity: f32, destination_out: bool, alpha: u8) {
      for dst_alpha in [0,113,255] {
        compare_dst(case, opacity,destination_out,alpha,dst_alpha);
      }
    }
    fn compare_dst(case: &Case, opacity: f32, destination_out: bool, alpha: u8, dst_alpha:u8) {
        let (w, h) = case.destination;
        let area =
            window::IntRect::from_xywh(case.window.0, case.window.1, case.window.2, case.window.3)
                .unwrap();
        let src = source(case.source, alpha);
        let mut full = stock::Pixmap::new(w, h).unwrap();
        full.fill(stock::Color::from_rgba8(37, 93, 171, dst_alpha));
        let mut bytes = crop(&full, area);
        let paint = stock::PixmapPaint {
            opacity,
            blend_mode: if destination_out {
                stock::BlendMode::DestinationOut
            } else {
                stock::BlendMode::SourceOver
            },
            quality: stock::FilterQuality::Nearest,
        };
        full.draw_pixmap(
            case.placement.0,
            case.placement.1,
            src.as_ref(),
            &paint,
            stock::Transform::identity(),
            None,
        );
        let expected = crop(&full, area);
        {
            // Actual candidate arm retains only its destination and planned source.
            let required = window::WindowPixmap::required_bytes(w, h, area).unwrap();
            let mut dst = window::WindowPixmap::new(
                &mut bytes,
                w,
                h,
                area,
                window::WindowBudget::new(required),
            )
            .unwrap();
            if let Some(plan) = dst
                .plan_nearest_layer(
                    case.placement.0,
                    case.placement.1,
                    case.source.0,
                    case.source.1,
                    window::WindowBudget::new(usize::MAX),
                )
                .unwrap()
            {
                let captured = plan.source_window();
                let compact_source = crop(&src, captured);
                let input = window::WindowSourceRef::new(
                    &compact_source,
                    case.source.0,
                    case.source.1,
                    captured,
                )
                .unwrap();
                dst.draw_nearest_layer(
                    &plan,
                    input,
                    opacity,
                    if destination_out {
                        window::BlendMode::DestinationOut
                    } else {
                        window::BlendMode::SourceOver
                    },
                )
                .unwrap();
            }
        }
        assert_eq!(bytes, expected, "placement={:?} area={area:?} opacity={opacity} out={destination_out} source_alpha={alpha}", case.placement);
    }

    #[test]
    fn compact_retained_nearest_layer_is_exact_at_canonical_tile_edges() {
        for case in [
            Case {
                destination: (63, 41),
                source: (43, 29),
                placement: (5, 7),
                window: (13, 11, 17, 13),
            },
            Case {
                destination: (24580, 32),
                source: (24570, 19),
                placement: (-3, 4),
                window: (8187, 7, 31, 13),
            },
            Case {
                destination: (33, 24580),
                source: (19, 24570),
                placement: (4, -3),
                window: (7, 8187, 13, 17),
            },
            Case {
                destination: (33, 24580),
                source: (19, 24570),
                placement: (4, -3),
                window: (7, 16380, 13, 17),
            },
            Case {
                destination: (63, 41),
                source: (43, 29),
                placement: (-9, -7),
                window: (0, 0, 17, 13),
            },
        ] {
            for opacity in [0.0, 0.37, 1.0] {
                for destination_out in [false, true] {
                    for alpha in [0, 173, 255] {
                        compare(&case, opacity, destination_out, alpha);
                    }
                }
            }
        }
    }

    #[test]
    fn tails_and_small_large_coordinate_sources() {
      for tail in 1..=17 {
        compare(&Case { destination:(24590,29), source:(24580,23), placement:(-3,1),window:(16378,3,tail,5) },0.37,false,173);
      }
      for origin in [16777214,16777215,16777216,16777217] {
       for size in [1,2,3,8,9] {
        compare_dst(&Case { destination:(16777249,1),source:(size,1),placement:(origin,0),window:(origin-1,0,size+2,1) },0.37,false,173,113);
       }
      }
    }
    #[test]
    fn stock_opacity_normalization_is_preserved() {
        let case = Case { destination:(63,41),source:(43,29),placement:(5,7),window:(13,11,17,13) };
        for opacity in [-2.0,2.0,f32::NAN,f32::INFINITY,f32::NEG_INFINITY] {
            for destination_out in [false,true] { compare(&case,opacity,destination_out,173); }
        }
    }
    #[test]
    fn source_footprint_preserves_large_integer_float_phase() {
        // Source/destination byte extent is deliberately test-oracle-only. Candidate
        // source planning must use canonical Gather indices rather than x subtraction.
        compare(
            &Case {
                destination: (16777249, 1),
                source: (23, 1),
                placement: (16777214, 0),
                window: (16777215, 0, 9, 1),
            },
            0.37,
            false,
            173,
        );
    }
    #[test]
    fn insufficient_capture_and_foreign_plan_fail_before_effects() {
        let area = window::IntRect::from_xywh(7, 3, 17, 13).unwrap();
        let required = window::WindowPixmap::required_bytes(64, 32, area).unwrap();
        let budget = window::WindowBudget::new(required);
        let mut bytes = vec![37; 17 * 13 * 4];
        let original = bytes.clone();
        let plan = {
            let dst = window::WindowPixmap::new(&mut bytes, 64, 32, area, budget).unwrap();
            dst.plan_nearest_layer(2, 1, 32, 20, window::WindowBudget::new(usize::MAX)).unwrap().unwrap()
        };
        let capture = plan.source_window();
        assert!(capture.width() > 1);
        let undersized = window::IntRect::from_xywh(
            capture.x(),
            capture.y(),
            capture.width() - 1,
            capture.height(),
        )
        .unwrap();
        let short_bytes = vec![0; undersized.width() as usize * undersized.height() as usize * 4];
        let source = window::WindowSourceRef::new(&short_bytes, 32, 20, undersized).unwrap();
        {
            let mut dst = window::WindowPixmap::new(&mut bytes, 64, 32, area, budget).unwrap();
            assert!(dst
                .draw_nearest_layer(&plan, source, 1.0, window::BlendMode::SourceOver)
                .is_err());
        }
        assert_eq!(bytes, original);
        let captured_bytes = vec![0; capture.width() as usize * capture.height() as usize * 4];
        {
            let source = window::WindowSourceRef::new(&captured_bytes, 33, 20, capture).unwrap();
            let mut dst = window::WindowPixmap::new(&mut bytes, 64, 32, area, budget).unwrap();
            assert!(dst
                .draw_nearest_layer(&plan, source, 1.0, window::BlendMode::SourceOver)
                .is_err());
        }
        assert_eq!(bytes, original);
        {
            let source = window::WindowSourceRef::new(&captured_bytes, 32, 20, capture).unwrap();
            let foreign = window::IntRect::from_xywh(8, 3, 17, 13).unwrap();
            let mut dst = window::WindowPixmap::new(&mut bytes, 64, 32, foreign, budget).unwrap();
            assert!(dst
                .draw_nearest_layer(&plan, source, 1.0, window::BlendMode::SourceOver)
                .is_err());
        }
        assert_eq!(bytes, original);
    }
    #[test]
    fn compact_masked_source_layer_then_opacity_composition_is_exact() {
        let area = window::IntRect::from_xywh(17, 19, 31, 27).unwrap();
        let mut full = stock::Pixmap::new(128, 96).unwrap();
        full.fill(stock::Color::from_rgba8(37, 93, 171, 113));
        let mut bytes = crop(&full, area);
        let budget =
            window::WindowBudget::new(window::WindowPixmap::required_bytes(128, 96, area).unwrap());
        let plan = {
            let dst = window::WindowPixmap::new(&mut bytes, 128, 96, area, budget).unwrap();
            dst.plan_nearest_layer(-7, 9, 96, 73, window::WindowBudget::new(usize::MAX)).unwrap().unwrap()
        };
        let capture = plan.source_window();
        let mut source_full = stock::Pixmap::new(96, 73).unwrap();
        let mut source_bytes = vec![0; capture.width() as usize * capture.height() as usize * 4];
        let mut sp = stock::Paint::default();
        sp.set_color_rgba8(213, 25, 37, 173);
        sp.anti_alias = true;
        let sr = stock::Rect::from_xywh(1.25, 2.375, 87.5, 65.25).unwrap();
        source_full.fill_path(
            &stock::PathBuilder::from_rect(sr),
            &sp,
            stock::FillRule::Winding,
            stock::Transform::from_rotate_at(7.5, 48.0, 36.0),
            None,
        );
        let mut sm = stock::Mask::new(96, 73).unwrap();
        let mr = stock::Rect::from_xywh(22.25, 13.5, 19.75, 28.375).unwrap();
        sm.fill_path(
            &stock::PathBuilder::from_rect(mr),
            stock::FillRule::Winding,
            true,
            stock::Transform::identity(),
        );
        sm.invert();
        source_full.apply_mask(&sm);
        {
            let source_budget = window::WindowBudget::new(
                window::WindowPixmap::required_bytes(96, 73, capture).unwrap(),
            );
            let mut compact =
                window::WindowPixmap::new(&mut source_bytes, 96, 73, capture, source_budget)
                    .unwrap();
            let mut wp = window::Paint::default();
            wp.set_color_rgba8(213, 25, 37, 173);
            wp.anti_alias = true;
            let wr = window::Rect::from_xywh(1.25, 2.375, 87.5, 65.25).unwrap();
            compact.fill_path(
                &window::PathBuilder::from_rect(wr),
                &wp,
                window::FillRule::Winding,
                window::Transform::from_rotate_at(7.5, 48.0, 36.0),
                None,
            );
            let mask_budget = window::WindowBudget::new(
                window::WindowMask::required_bytes(96, 73, capture).unwrap(),
            );
            let mut wm = window::WindowMask::new(96, 73, capture, mask_budget).unwrap();
            let wr = window::Rect::from_xywh(22.25, 13.5, 19.75, 28.375).unwrap();
            wm.fill_path(
                &window::PathBuilder::from_rect(wr),
                window::FillRule::Winding,
                true,
                window::Transform::identity(),
            );
            wm.invert();
            compact.apply_window_mask(&wm).unwrap();
        }
        assert_eq!(source_bytes, crop(&source_full, capture));
        full.draw_pixmap(
            -7,
            9,
            source_full.as_ref(),
            &stock::PixmapPaint {
                opacity: 0.37,
                ..stock::PixmapPaint::default()
            },
            stock::Transform::identity(),
            None,
        );
        {
            let mut dst = window::WindowPixmap::new(&mut bytes, 128, 96, area, budget).unwrap();
            let input = window::WindowSourceRef::new(&source_bytes, 96, 73, capture).unwrap();
            dst.draw_nearest_layer(&plan, input, 0.37, window::BlendMode::SourceOver)
                .unwrap();
        }
        assert_eq!(bytes, crop(&full, area));
    }
}
