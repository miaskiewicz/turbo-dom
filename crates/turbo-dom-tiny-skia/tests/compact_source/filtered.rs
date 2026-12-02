use stock as s;
use window as w;
fn unlimited() -> w::WindowBudget {
    w::WindowBudget::new(usize::MAX)
}
fn crop(p: &s::Pixmap, r: w::IntRect) -> Vec<u8> {
    let mut o = Vec::new();
    for y in r.top()..r.bottom() {
        let at = (y as usize * p.width() as usize + r.left() as usize) * 4;
        o.extend_from_slice(&p.data()[at..at + r.width() as usize * 4]);
    }
    o
}
fn source(width: u32, height: u32, alpha: u8) -> s::Pixmap {
    let mut p = s::Pixmap::new(width, height).unwrap();
    for (i, px) in p.pixels_mut().iter_mut().enumerate() {
        let a = if i % 11 == 0 { 0 } else { alpha };
        *px = s::Color::from_rgba8(
            (i * 17 % 256) as u8,
            (i * 37 % 256) as u8,
            (i * 71 % 256) as u8,
            a,
        )
        .premultiply()
        .to_color_u8();
    }
    p
}
struct Case {
    dest: (u32, u32),
    src: (u32, u32),
    at: (i32, i32),
    area: (i32, i32, u32, u32),
    ts: w::Transform,
    quality: w::FilterQuality,
}
fn compare(c: &Case, opacity: f32, out: bool, alpha: u8) -> Option<(w::IntRect, u64, u64)> {
    let area = w::IntRect::from_xywh(c.area.0, c.area.1, c.area.2, c.area.3).unwrap();
    let src = source(c.src.0, c.src.1, alpha);
    let mut full = s::Pixmap::new(c.dest.0, c.dest.1).unwrap();
    full.fill(s::Color::from_rgba8(37, 93, 171, 113));
    let mut bytes = crop(&full, area);
    let blend = if out {
        w::BlendMode::DestinationOut
    } else {
        w::BlendMode::SourceOver
    };
    let q = if c.quality == w::FilterQuality::Nearest {
        s::FilterQuality::Nearest
    } else {
        s::FilterQuality::Bilinear
    };
    let ts = s::Transform::from_row(c.ts.sx, c.ts.ky, c.ts.kx, c.ts.sy, c.ts.tx, c.ts.ty);
    full.draw_pixmap(
        c.at.0,
        c.at.1,
        src.as_ref(),
        &s::PixmapPaint {
            opacity,
            blend_mode: if out {
                s::BlendMode::DestinationOut
            } else {
                s::BlendMode::SourceOver
            },
            quality: q,
        },
        ts,
        None,
    );
    let mut dst = w::WindowPixmap::new(&mut bytes, c.dest.0, c.dest.1, area, unlimited()).unwrap();
    let spec = w::ImageWindowSpec::new(
        w::IntSize::from_wh(c.src.0, c.src.1).unwrap(),
        c.at,
        c.ts,
        c.quality,
    )
    .unwrap();
    let result = if let Some(plan) = dst.plan_image_window(spec, unlimited()).unwrap() {
        let r = plan.source_window();
        let compact = crop(&src, r);
        let input = w::WindowSourceRef::new(&compact, c.src.0, c.src.1, r).unwrap();
        dst.draw_image_window(&plan, input, opacity, blend).unwrap();
        Some((r, plan.retained_lanes(), plan.gather_calls()))
    } else {
        None
    };
    assert_eq!(
        bytes,
        crop(&full, area),
        "area={:?} at={:?} ts={:?} q={:?} alpha={alpha} opacity={opacity} out={out}",
        c.area,
        c.at,
        c.ts,
        c.quality
    );
    result
}
#[test]
fn producer_exact_transforms_reduce_source_under_64k() {
    for (ts, q) in [
        (
            w::Transform::from_translate(31., 30.),
            w::FilterQuality::Nearest,
        ),
        (
            w::Transform::from_row(
                0.98162717, 0.190809, -0.190809, 0.98162717, 125.041016, -47.653133,
            ),
            w::FilterQuality::Bilinear,
        ),
    ] {
        let c = Case {
            dest: (1024, 1024),
            src: (900, 900),
            at: (0, 0),
            area: (100, 100, 16, 16),
            ts,
            quality: q,
        };
        let (r, lanes, calls) = compare(&c, 1., false, 173).unwrap();
        let size = r.width() as usize * r.height() as usize * 4;
        assert!(size <= 65536);
        eprintln!("PRODUCER-GRID quality={q:?} source_window={r:?} bytes={size} original_bytes=3240000 lanes={lanes} gathers={calls}");
    }
}
#[test]
fn rotated_scaled_fractional_tails_and_alpha_match_unmodified_stock() {
    for tail in 1..=17 {
        for q in [w::FilterQuality::Nearest, w::FilterQuality::Bilinear] {
            for alpha in [0, 113, 255] {
                for opacity in [0., 0.37, 1., f32::NAN] {
                    for out in [false, true] {
                        let c = Case {
                            dest: (101, 83),
                            src: (39, 31),
                            at: (-3, 4),
                            area: (24, 17, tail, 19),
                            ts: w::Transform::from_translate(22.375, 10.125)
                                .pre_rotate(11.)
                                .pre_scale(1.13, 0.91),
                            quality: q,
                        };
                        compare(&c, opacity, out, alpha);
                    }
                }
            }
        }
    }
}
#[test]
fn clamped_filter_edges_include_four_neighbors() {
    let c = Case {
        dest: (20, 20),
        src: (3, 3),
        at: (0, 0),
        area: (0, 0, 3, 3),
        ts: w::Transform::from_translate(-0.1, -0.2).pre_scale(1.7, 1.9),
        quality: w::FilterQuality::Bilinear,
    };
    let (r, lanes, _) = compare(&c, 1., false, 255).unwrap();
    assert_eq!(r, w::IntRect::from_xywh(0, 0, 3, 2).unwrap());
    assert_eq!(lanes, 36);
}
#[test]
fn nonzero_original_source_window_is_not_rebased() {
    let c = Case {
        dest: (1024, 1024),
        src: (111, 97),
        at: (0, 0),
        area: (212, 181, 17, 13),
        ts: w::Transform::from_translate(181.125, 153.5).pre_rotate(-7.),
        quality: w::FilterQuality::Bilinear,
    };
    compare(&c, 0.37, true, 113).unwrap();
}
#[test]
fn tile_and_float_boundary_match_stock() {
    for (area, ts) in [
        (
            (8190, 9, 17, 7),
            w::Transform::from_translate(8183.375, 3.125).pre_rotate(4.),
        ),
        (
            (16378, 7, 17, 9),
            w::Transform::from_translate(16370.25, 1.375).pre_rotate(-3.),
        ),
    ] {
        let c = Case {
            dest: (24580, 31),
            src: (47, 29),
            at: (0, 0),
            area,
            ts,
            quality: w::FilterQuality::Bilinear,
        };
        compare(&c, 0.37, false, 173).unwrap();
    }
    let c = Case {
        dest: (16777249, 1),
        src: (23, 1),
        at: (16777214, 0),
        area: (16777216, 0, 1, 1),
        ts: w::Transform::identity(),
        quality: w::FilterQuality::Bilinear,
    };
    compare(&c, 0.37, false, 113).unwrap();
}
#[test]
fn budget_nohit_and_reserve_failures_are_prewrite() {
    let area = w::IntRect::from_xywh(8, 8, 7, 9).unwrap();
    let mut b = vec![27; 7 * 9 * 4];
    let before = b.clone();
    let dst = w::WindowPixmap::new(&mut b, 64, 48, area, unlimited()).unwrap();
    w::window_scratch_stats::fail_allocation_after(0);
    let cost = dst.source_planning_cost().unwrap();
    w::window_scratch_stats::reset();
    assert_eq!(cost.replay_backing_bytes(), 7 * 9 * 4);
    assert_eq!(cost.replay_scratch_bytes(), 64 * 5);
    assert_eq!(
        cost.additional_bytes(),
        cost.replay_backing_bytes() + cost.replay_scratch_bytes() + cost.probe_bytes()
    );
    assert_eq!(
        cost.peak_bytes(),
        cost.target_bytes() + cost.additional_bytes()
    );
    let spec = w::ImageWindowSpec::new(
        w::IntSize::from_wh(8, 8).unwrap(),
        (0, 0),
        w::Transform::from_translate(500., 0.),
        w::FilterQuality::Bilinear,
    )
    .unwrap();
    assert!(matches!(
        dst.plan_image_window(spec, w::WindowBudget::new(cost.peak_bytes() - 1)),
        Err(w::WindowError::BudgetExceeded { .. })
    ));
    for fail in 0..3 {
        w::window_scratch_stats::fail_allocation_after(fail);
        assert!(matches!(
            dst.plan_image_window(spec, unlimited()),
            Err(w::WindowError::AllocationFailed)
        ));
        w::window_scratch_stats::reset();
    }
    assert!(dst.plan_image_window(spec, unlimited()).unwrap().is_none());
    assert!(dst
        .plan_nearest_layer(500, 0, 8, 8, unlimited())
        .unwrap()
        .is_none());
    drop(dst);
    assert_eq!(b, before);
}
#[test]
fn nohit_nan_singular_and_typed_quality_refusal() {
    let r = w::IntRect::from_xywh(0, 0, 4, 4).unwrap();
    let mut bytes = vec![17; 64];
    for ts in [
        w::Transform::from_scale(0., 0.),
        w::Transform::from_translate(f32::NAN, 0.),
        w::Transform::from_translate(f32::INFINITY, 0.),
    ] {
        let dst = w::WindowPixmap::new(&mut bytes, 16, 16, r, unlimited()).unwrap();
        let spec = w::ImageWindowSpec::new(
            w::IntSize::from_wh(4, 4).unwrap(),
            (0, 0),
            ts,
            w::FilterQuality::Bilinear,
        )
        .unwrap();
        assert!(dst.plan_image_window(spec, unlimited()).unwrap().is_none());
    }
    assert_eq!(bytes, vec![17; 64]);
    assert!(matches!(
        w::ImageWindowSpec::new(
            w::IntSize::from_wh(4, 4).unwrap(),
            (0, 0),
            w::Transform::identity(),
            w::FilterQuality::Bicubic
        ),
        Err(w::WindowError::UnsupportedQuality)
    ));
}
#[test]
fn foreign_destination_source_coverage_and_blend_refuse_before_write() {
    let area = w::IntRect::from_xywh(8, 8, 17, 13).unwrap();
    let mut b = vec![77; 17 * 13 * 4];
    let mut dst = w::WindowPixmap::new(&mut b, 64, 48, area, unlimited()).unwrap();
    let spec = w::ImageWindowSpec::new(
        w::IntSize::from_wh(32, 32).unwrap(),
        (0, 0),
        w::Transform::from_translate(0.375, 0.125).pre_rotate(4.),
        w::FilterQuality::Bilinear,
    )
    .unwrap();
    let p = dst.plan_image_window(spec, unlimited()).unwrap().unwrap();
    let r = p.source_window();
    let pixels = vec![0; r.width() as usize * r.height() as usize * 4];
    let input = w::WindowSourceRef::new(&pixels, 32, 32, r).unwrap();
    assert_eq!(
        dst.draw_image_window(&p, input, 1., w::BlendMode::Multiply),
        Err(w::WindowError::UnsupportedBlend)
    );
    let small = w::IntRect::from_xywh(r.left(), r.top(), r.width() - 1, r.height()).unwrap();
    let missing = vec![0; small.width() as usize * small.height() as usize * 4];
    assert_eq!(
        dst.draw_image_window(
            &p,
            w::WindowSourceRef::new(&missing, 32, 32, small).unwrap(),
            1.,
            w::BlendMode::SourceOver
        ),
        Err(w::WindowError::ForeignSource)
    );
    drop(dst);
    let before = b.clone();
    let mut foreign = w::WindowPixmap::new(&mut b, 65, 48, area, unlimited()).unwrap();
    assert_eq!(
        foreign.draw_image_window(&p, input, 1., w::BlendMode::SourceOver),
        Err(w::WindowError::ForeignSource)
    );
    drop(foreign);
    assert_eq!(b, before);
    assert_eq!(b, vec![77; 17 * 13 * 4]);
}
#[test]
fn public_send_sync_is_preserved() {
    fn both<T: Send + Sync>() {}
    both::<w::Pattern<'static>>();
    both::<w::Shader<'static>>();
    both::<w::Paint<'static>>();
    both::<w::ImageWindowSpec>();
    both::<w::ImageWindowPlan>();
    both::<w::SourcePlanningCost>();
}
#[test]
fn rotated_filtered_draw_preserves_nested_aa_clip_compositing() {
    for out in [false, true] {
        let area = w::IntRect::from_xywh(19, 13, 23, 21).unwrap();
        let mut full = s::Pixmap::new(91, 73).unwrap();
        full.fill(s::Color::from_rgba8(13, 91, 61, 173));
        let mut bytes = crop(&full, area);
        let src = source(59, 47, 137);
        let ts = w::Transform::from_translate(11.375, 3.125).pre_rotate(13.);
        let mut mask = s::Mask::new(91, 73).unwrap();
        let circle = s::PathBuilder::from_circle(32.25, 28.75, 20.375).unwrap();
        mask.fill_path(
            &circle,
            s::FillRule::Winding,
            true,
            s::Transform::identity(),
        );
        let mut inner = s::Mask::new(91, 73).unwrap();
        let circle = s::PathBuilder::from_circle(22.125, 18.25, 9.75).unwrap();
        inner.fill_path(
            &circle,
            s::FillRule::Winding,
            true,
            s::Transform::identity(),
        );
        inner.invert();
        full.draw_pixmap(
            0,
            0,
            src.as_ref(),
            &s::PixmapPaint {
                opacity: 0.37,
                blend_mode: if out {
                    s::BlendMode::DestinationOut
                } else {
                    s::BlendMode::SourceOver
                },
                quality: s::FilterQuality::Bilinear,
            },
            s::Transform::from_row(ts.sx, ts.ky, ts.kx, ts.sy, ts.tx, ts.ty),
            None,
        );
        full.apply_mask(&mask);
        full.apply_mask(&inner);
        let mut dst = w::WindowPixmap::new(&mut bytes, 91, 73, area, unlimited()).unwrap();
        let spec = w::ImageWindowSpec::new(
            w::IntSize::from_wh(59, 47).unwrap(),
            (0, 0),
            ts,
            w::FilterQuality::Bilinear,
        )
        .unwrap();
        let p = dst.plan_image_window(spec, unlimited()).unwrap().unwrap();
        let r = p.source_window();
        let compact = crop(&src, r);
        dst.draw_image_window(
            &p,
            w::WindowSourceRef::new(&compact, 59, 47, r).unwrap(),
            0.37,
            if out {
                w::BlendMode::DestinationOut
            } else {
                w::BlendMode::SourceOver
            },
        )
        .unwrap();
        let mut mask = w::WindowMask::new(91, 73, area, unlimited()).unwrap();
        mask.fill_path(
            &w::PathBuilder::from_circle(32.25, 28.75, 20.375).unwrap(),
            w::FillRule::Winding,
            true,
            w::Transform::identity(),
        );
        let mut inner = w::WindowMask::new(91, 73, area, unlimited()).unwrap();
        inner.fill_path(
            &w::PathBuilder::from_circle(22.125, 18.25, 9.75).unwrap(),
            w::FillRule::Winding,
            true,
            w::Transform::identity(),
        );
        inner.invert();
        dst.apply_window_mask(&mask).unwrap();
        dst.apply_window_mask(&inner).unwrap();
        drop(dst);
        assert_eq!(bytes, crop(&full, area));
    }
}
