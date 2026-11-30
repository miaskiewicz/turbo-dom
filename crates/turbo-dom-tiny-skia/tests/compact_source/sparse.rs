use window as w;
fn budget() -> w::WindowBudget {
    w::WindowBudget::new(4 * 1024 * 1024)
}
fn crop(p: &w::Pixmap, r: w::IntRect) -> Vec<u8> {
    (r.top()..r.bottom())
        .flat_map(|y| {
            let i = (y as usize * p.width() as usize + r.left() as usize) * 4;
            p.data()[i..i + r.width() as usize * 4].to_vec()
        })
        .collect()
}
#[test]
fn sparse_minification_and_wrapped_patterns_are_exact() {
    let mut source = w::Pixmap::new(900, 900).unwrap();
    for (i, p) in source.pixels_mut().iter_mut().enumerate() {
        *p = w::Color::from_rgba8(i as u8, (i * 3) as u8, (i * 11) as u8, 191)
            .premultiply()
            .to_color_u8();
    }
    for quality in [w::FilterQuality::Nearest, w::FilterQuality::Bilinear] {
        for rotated in [false, true] {
            for seam in [false, true] {
                compare_pattern(&source, quality, rotated, seam);
            }
        }
    }
}
fn compare_pattern(source: &w::Pixmap, quality: w::FilterQuality, rotated: bool, seam: bool) {
    let area = w::IntRect::from_xywh(
        if seam { 895 } else { 100 },
        if seam { 895 } else { 100 },
        16,
        16,
    )
    .unwrap();
    let mut bytes = vec![0; 1024];
    let mut dst = w::WindowPixmap::new(&mut bytes, 1024, 1024, area, budget()).unwrap();
    let transform = if rotated {
        w::Transform::from_rotate_at(0.35, 900., 900.)
    } else {
        w::Transform::identity()
    };
    let rect = w::Rect::from_xywh(0.25, 0.125, 1023., 1023.).unwrap();
    let shader_transform =
        w::Transform::from_scale(if seam { 1. } else { 0.02 }, if seam { 1. } else { 0.02 });
    let spec = w::SparseSourceSpec::Rectangle {
        source: w::IntSize::from_wh(source.width(), source.height()).unwrap(),
        rect,
        source_transform: shader_transform,
        transform,
        quality,
        spread: w::SpreadMode::Repeat,
        anti_alias: rotated,
    };
    let plan = dst.plan_sparse_source(spec, budget()).unwrap().unwrap();
    let pixels: Vec<u8> = plan
        .indices()
        .flat_map(|i| {
            source.data()[i as usize * 4..i as usize * 4 + 4]
                .iter()
                .copied()
        })
        .collect();
    assert!(pixels.len() <= 16 * 16 * 4 * 4, "{}", pixels.len());
    let mut full = w::Pixmap::new(1024, 1024).unwrap();
    let paint = w::Paint {
        shader: w::Pattern::new(
            source.as_ref(),
            w::SpreadMode::Repeat,
            quality,
            1.,
            shader_transform,
        ),
        anti_alias: rotated,
        ..w::Paint::default()
    };
    full.fill_rect(rect, &paint, transform, None);
    dst.draw_sparse_source(
        &plan,
        plan.source(&pixels).unwrap(),
        1.,
        w::BlendMode::SourceOver,
    )
    .unwrap();
    drop(dst);
    assert_eq!(bytes, crop(&full, area), "{quality:?}/{rotated}/{seam}");
}
#[test]
fn sparse_source_identity_and_budget_fail_before_writes() {
    let area = w::IntRect::from_xywh(0, 0, 4, 4).unwrap();
    let mut bytes = vec![19; 64];
    let spec = w::SparseSourceSpec::Image(
        w::ImageWindowSpec::new(
            w::IntSize::from_wh(16, 16).unwrap(),
            (0, 0),
            w::Transform::identity(),
            w::FilterQuality::Bilinear,
        )
        .unwrap(),
    );
    let mut dst = w::WindowPixmap::new(&mut bytes, 16, 16, area, budget()).unwrap();
    let p = dst.plan_sparse_source(spec, budget()).unwrap().unwrap();
    let q = dst.plan_sparse_source(spec, budget()).unwrap().unwrap();
    let px = vec![0; p.source_pixels() * 4];
    assert!(p.source(&px[..px.len() - 1]).is_err());
    assert!(dst
        .draw_sparse_source(&p, q.source(&px).unwrap(), 1., w::BlendMode::SourceOver)
        .is_err());
    assert!(dst
        .plan_sparse_source(spec, w::WindowBudget::new(p.planning_peak_bytes() - 1))
        .is_err());
    drop(dst);
    assert_eq!(bytes, vec![19; 64]);
    fn traits<T: Send + Sync>() {}
    traits::<w::SparseSourcePlan>();
}

#[test]
fn sparse_quality_geometry_and_nohit_refuse_without_effects() {
    let window = w::IntRect::from_xywh(0, 0, 4, 4).unwrap();
    let mut bytes = vec![31; 64];
    let dst = w::WindowPixmap::new(&mut bytes, 16, 16, window, budget()).unwrap();
    let rect = w::Rect::from_xywh(0., 0., 16., 16.).unwrap();
    let spec = |source, quality, spread, source_transform| w::SparseSourceSpec::Rectangle {
        source,
        rect,
        source_transform,
        transform: w::Transform::identity(),
        quality,
        spread,
        anti_alias: true,
    };
    let size = w::IntSize::from_wh(16, 16).unwrap();
    assert!(dst
        .plan_sparse_source(
            spec(
                size,
                w::FilterQuality::Bicubic,
                w::SpreadMode::Pad,
                w::Transform::identity()
            ),
            budget()
        )
        .is_err());
    assert!(dst
        .plan_sparse_source(
            spec(
                size,
                w::FilterQuality::Nearest,
                w::SpreadMode::Reflect,
                w::Transform::identity()
            ),
            budget()
        )
        .is_err());
    let huge = w::IntSize::from_wh(0x2000_0000, 1).unwrap();
    assert!(dst
        .plan_sparse_source(
            spec(
                huge,
                w::FilterQuality::Nearest,
                w::SpreadMode::Pad,
                w::Transform::identity()
            ),
            budget()
        )
        .is_err());
    let nohit = w::SparseSourceSpec::Rectangle {
        source: size,
        rect,
        source_transform: w::Transform::identity(),
        transform: w::Transform::from_translate(100., 100.),
        quality: w::FilterQuality::Bilinear,
        spread: w::SpreadMode::Repeat,
        anti_alias: true,
    };
    assert!(dst.plan_sparse_source(nohit, budget()).unwrap().is_none());
    assert!(dst
        .plan_sparse_source(nohit, w::WindowBudget::new(1))
        .is_err());
    drop(dst);
    assert_eq!(bytes, vec![31; 64]);
}
