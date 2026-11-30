#[cfg(test)]
mod tests {
    macro_rules! scene {
        ($name:ident, $skia:ident) => {
            fn $name(
                width: u32,
                height: u32,
                region: Option<(u32, u32, u32, u32)>,
                case: u32,
            ) -> Vec<u8> {
                use $skia::*;
                let (x, y, w, h) = region.unwrap_or((0, 0, width, height));
                let mut data = vec![0; (w * h * 4) as usize];
                let mut full = Pixmap::new(width, height).unwrap();
                // A nontrivial premultiplied initial destination exercises destination reads.
                full.fill(Color::from_rgba8(37, 93, 171, 113));
                for row in 0..h {
                    let src = ((y + row) * width + x) * 4;
                    let dst = row * w * 4;
                    data[dst as usize..(dst + w * 4) as usize]
                        .copy_from_slice(&full.data()[src as usize..(src + w * 4) as usize]);
                }
                let mut paint = Paint::default();
                paint.anti_alias = case % 2 == 0;
                paint.force_hq_pipeline = case & 2 != 0;
                paint.set_color_rgba8(201, 42, 99, 157);
                let mut source = Pixmap::new(7, 5).unwrap();
                for (i, p) in source.pixels_mut().iter_mut().enumerate() {
                    *p = Color::from_rgba8((i * 7) as u8, (i * 13) as u8, 99, 191)
                        .premultiply()
                        .to_color_u8();
                }
                if case >= 4 && case < 8 {
                    paint.shader = LinearGradient::new(
                        Point::from_xy(0.375, -0.25),
                        Point::from_xy(width as f32 - 0.375, 19.25),
                        vec![
                            GradientStop::new(0.0, Color::from_rgba8(213, 25, 37, 131)),
                            GradientStop::new(0.47, Color::from_rgba8(0, 203, 117, 237)),
                            GradientStop::new(1.0, Color::from_rgba8(13, 53, 239, 177)),
                        ],
                        SpreadMode::Reflect,
                        Transform::from_translate(0.125, 0.375),
                    )
                    .unwrap();
                }
                if case >= 8 {
                    paint.shader = Pattern::new(
                        source.as_ref(),
                        SpreadMode::Repeat,
                        FilterQuality::Bicubic,
                        0.83,
                        Transform::from_scale(1.175, 0.875).post_translate(0.375, 0.25),
                    );
                }
                let mut mask = Mask::new(width, height).unwrap();
                for (i, a) in mask.data_mut().iter_mut().enumerate() {
                    *a = ((i * 17 + 31) % 256) as u8;
                }
                let mask = if case & 1 != 0 { Some(&mask) } else { None };
                let mut pb = PathBuilder::new();
                pb.move_to(-0.375, 2.125);
                pb.cubic_to(
                    width as f32 * 0.3,
                    -3.25,
                    width as f32 * 0.7,
                    25.375,
                    width as f32 + 0.25,
                    3.875,
                );
                pb.line_to(width as f32 - 0.125, 20.375);
                pb.quad_to(width as f32 * 0.5, 14.875, -0.5, 23.125);
                pb.close();
                let path = pb.finish().unwrap();
                let transform = Transform::from_row(1.0, 0.000013, -0.0175, 0.99, 0.1875, 0.3125);
                macro_rules! draw {
                    ($dst:expr) => {{
                        $dst.fill_rect(
                            Rect::from_xywh(-0.375, 0.625, width as f32 + 0.75, 19.875).unwrap(),
                            &paint,
                            Transform::identity(),
                            mask,
                        );
                        $dst.fill_path(&path, &paint, FillRule::EvenOdd, transform, mask);
                        paint.blend_mode = BlendMode::Multiply;
                        $dst.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::from_translate(0.125, -0.375),
                            mask,
                        );
                        if case >= 12 {
                            let image_paint = PixmapPaint {
                                quality: [
                                    FilterQuality::Nearest,
                                    FilterQuality::Bilinear,
                                    FilterQuality::Bicubic,
                                ][(case % 3) as usize],
                                opacity: 0.79,
                                ..PixmapPaint::default()
                            };
                            for image_x in [3, 8189, 16382, 24557] {
                                $dst.draw_pixmap(
                                    image_x,
                                    8,
                                    source.as_ref(),
                                    &image_paint,
                                    Transform::from_row(1.0, 0.00001, 0.0175, 1.0, 0.375, 0.125),
                                    mask,
                                );
                            }
                            let mut stroke = Stroke::default();
                            stroke.width = if case % 2 == 0 { 0.375 } else { 2.125 };
                            $dst.stroke_path(&path, &paint, &stroke, transform, mask);
                        }
                    }};
                }
                if let Some(_) = region {
                    window_draw!($skia, data, width, height, x, y, w, h, draw);
                } else {
                    draw!(&mut full);
                    data = full.data().to_vec();
                }
                data
            }
        };
    }
    // Stock has no WindowPixmap. Its region arm is deliberately unreachable.
    macro_rules! window_draw {
        (window,$data:ident,$width:ident,$height:ident,$x:ident,$y:ident,$w:ident,$h:ident,$draw:ident) => {{
            let r = window::IntRect::from_xywh($x as i32, $y as i32, $w, $h).unwrap();
            let mut dst = window::WindowPixmap::new(
                &mut $data,
                $width,
                $height,
                r,
                window::WindowBudget::new(16 * 1024 * 1024),
            )
            .unwrap();
            $draw!(&mut dst);
        }};
        (stock,$($rest:tt)*) => {
            unreachable!()
        };
    }
    scene!(stock_scene, stock);
    scene!(window_scene, window);
    #[test]
    fn canonical_window_matches_stock() {
        let mut checks = 0;
        for width in [8190, 8191, 8192, 24580] {
            let height = 25;
            for case in 0..16 {
                let reference = stock_scene(width, height, None, case);
                // Full window must equal the stock renderer as well.
                assert_eq!(reference, window_scene(width, height, None, case));
                for (x, y, w, h) in [
                    (0, 0, width, height),
                    (3, 1, 17, 21),
                    (7, 2, 25, 19),
                    (width - 23, 3, 23, 17),
                ]
                .into_iter()
                .chain(if width > 16390 {
                    vec![(8187, 1, 23, 21), (16381, 2, 27, 19), (24550, 3, 23, 17)]
                } else {
                    vec![]
                }) {
                    let actual = window_scene(width, height, Some((x, y, w, h)), case);
                    let mut expected = Vec::new();
                    for row in y..y + h {
                        let start = ((row * width + x) * 4) as usize;
                        expected.extend_from_slice(&reference[start..start + (w * 4) as usize]);
                    }
                    if actual != expected {
                        let at = actual
                            .iter()
                            .zip(&expected)
                            .position(|(a, b)| a != b)
                            .unwrap();
                        panic!("width={width} case={case} window={x},{y},{w},{h} firstbyte={at} actual={} expected={}",actual[at],expected[at]);
                    }
                    checks += 1;
                }
            }
        }
        println!("EXACT_CANONICAL_WINDOW_CHECKS={checks}");
    }
    macro_rules! vertical {
        ($name:ident,$skia:ident) => {
            fn $name(region: Option<(u32, u32, u32, u32)>) -> Vec<u8> {
                use $skia::*;
                let (width, height) = (27, 24580);
                let (x, y, w, h) = region.unwrap_or((0, 0, width, height));
                let mut data = vec![0; (w * h * 4) as usize];
                let mut full = Pixmap::new(width, height).unwrap();
                let mut paint = Paint::default();
                paint.shader = LinearGradient::new(
                    Point::from_xy(0.25, 0.375),
                    Point::from_xy(26.75, 24579.75),
                    vec![
                        GradientStop::new(0.0, Color::from_rgba8(17, 231, 83, 213)),
                        GradientStop::new(1.0, Color::from_rgba8(239, 11, 117, 173)),
                    ],
                    SpreadMode::Pad,
                    Transform::identity(),
                )
                .unwrap();
                let mut pb = PathBuilder::new();
                pb.move_to(1.375, -0.25);
                pb.cubic_to(30.25, 8000.375, -3.125, 16385.75, 26.375, 24580.25);
                pb.line_to(2.125, 24580.5);
                pb.close();
                let path = pb.finish().unwrap();
                macro_rules! draw {
                    ($dst:expr) => {{
                        $dst.fill_rect(
                            Rect::from_xywh(0.375, -0.25, 26.25, 24580.75).unwrap(),
                            &paint,
                            Transform::identity(),
                            None,
                        );
                        $dst.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::from_translate(0.125, 0.375),
                            None,
                        );
                    }};
                }
                if region.is_some() {
                    window_draw!($skia, data, width, height, x, y, w, h, draw);
                } else {
                    draw!(&mut full);
                    data = full.data().to_vec();
                }
                data
            }
        };
    }
    vertical!(vertical_stock, stock);
    vertical!(vertical_window, window);
    #[test]
    fn vertical_third_tile_matches_stock() {
        let reference = vertical_stock(None);
        for (x, y, w, h) in [
            (0, 0, 27, 24580),
            (3, 8187, 17, 23),
            (1, 16381, 25, 27),
            (2, 24550, 23, 23),
        ] {
            let actual = vertical_window(Some((x, y, w, h)));
            let mut expected = Vec::new();
            for row in y..y + h {
                let start = ((row * 27 + x) * 4) as usize;
                expected.extend_from_slice(&reference[start..start + (w * 4) as usize]);
            }
            assert_eq!(actual, expected, "vertical window {x},{y},{w},{h}");
        }
        println!("EXACT_VERTICAL_WINDOW_CHECKS=4");
    }
    #[test]
    fn rejects_invalid_compact_destinations() {
        let r = window::IntRect::from_xywh(3, 2, 7, 5).unwrap();
        assert!(window::WindowPixmap::new(
            &mut [0; 139],
            20,
            10,
            r,
            window::WindowBudget::new(16 * 1024 * 1024)
        )
        .is_err());
        assert!(window::WindowPixmap::new(
            &mut [0; 141],
            20,
            10,
            r,
            window::WindowBudget::new(16 * 1024 * 1024)
        )
        .is_err());
        assert!(window::WindowPixmap::new(
            &mut [0; 140],
            9,
            10,
            r,
            window::WindowBudget::new(16 * 1024 * 1024)
        )
        .is_err());
        assert!(window::WindowPixmap::new(
            &mut [0; 140],
            20,
            6,
            r,
            window::WindowBudget::new(16 * 1024 * 1024)
        )
        .is_err());
        assert!(window::WindowPixmap::new(
            &mut [0; 140],
            0,
            10,
            r,
            window::WindowBudget::new(16 * 1024 * 1024)
        )
        .is_err());
        assert!(window::WindowPixmap::new(
            &mut [0; 140],
            20,
            10,
            r,
            window::WindowBudget::new(16 * 1024 * 1024)
        )
        .is_ok());
    }

    fn crop(data: &[u8], width: u32, r: (u32, u32, u32, u32), channels: u32) -> Vec<u8> {
        let (x, y, w, h) = r;
        let mut out = Vec::new();
        for row in y..y + h {
            let start = ((row * width + x) * channels) as usize;
            out.extend_from_slice(&data[start..start + (w * channels) as usize]);
        }
        out
    }
    #[test]
    fn compact_mask_pipeline_matches_canonical_mask() {
        let mut checks = 0;
        for width in [8190, 8191, 8192, 24580] {
            let height = 25;
            let path = window::PathBuilder::from_rect(
                window::Rect::from_xywh(-0.375, 1.125, width as f32 + 0.5, 22.75).unwrap(),
            );
            let mut pb = window::PathBuilder::new();
            pb.move_to(-0.25, 2.375);
            pb.cubic_to(
                width as f32 * 0.25,
                -2.125,
                width as f32 * 0.75,
                25.875,
                width as f32 + 0.375,
                3.125,
            );
            pb.line_to(width as f32 - 0.125, 22.5);
            pb.line_to(0.125, 21.875);
            pb.close();
            let cut = pb.finish().unwrap();
            for aa in [false, true] {
                for region in [
                    (0, 0, width, height),
                    (3, 1, 17, 21),
                    (7, 2, 25, 19),
                    (width - 23, 3, 23, 17),
                ]
                .into_iter()
                .chain(if width > 16390 {
                    vec![(8187, 1, 23, 21), (16381, 2, 27, 19), (24550, 3, 23, 17)]
                } else {
                    vec![]
                }) {
                    let r = window::IntRect::from_xywh(
                        region.0 as i32,
                        region.1 as i32,
                        region.2,
                        region.3,
                    )
                    .unwrap();
                    let mut compact = window::WindowMask::new(
                        width,
                        height,
                        r,
                        window::WindowBudget::new(16 * 1024 * 1024),
                    )
                    .unwrap();
                    let mut original = stock::Mask::new(width, height).unwrap();
                    let ts = window::Transform::from_translate(0.1875, -0.3125);
                    compact.fill_path(&path, window::FillRule::Winding, aa, ts);
                    original.fill_path(&path, stock::FillRule::Winding, aa, ts);
                    assert_eq!(compact.data(), crop(original.data(), width, region, 1));
                    checks += 1;
                    compact
                        .intersect_path(
                            &cut,
                            window::FillRule::EvenOdd,
                            aa,
                            window::Transform::identity(),
                        )
                        .unwrap();
                    original.intersect_path(
                        &cut,
                        stock::FillRule::EvenOdd,
                        aa,
                        window::Transform::identity(),
                    );
                    assert_eq!(compact.data(), crop(original.data(), width, region, 1));
                    checks += 1;
                    compact.invert();
                    original.invert();
                    assert_eq!(compact.data(), crop(original.data(), width, region, 1));
                    checks += 1;
                    let mut reference = stock::Pixmap::new(width, height).unwrap();
                    reference.fill(stock::Color::from_rgba8(31, 213, 111, 179));
                    let mut data = crop(reference.data(), width, region, 4);
                    let mut target = window::WindowPixmap::new(
                        &mut data,
                        width,
                        height,
                        r,
                        window::WindowBudget::new(16 * 1024 * 1024),
                    )
                    .unwrap();
                    let mut wp = window::Paint::default();
                    wp.set_color_rgba8(217, 41, 153, 191);
                    wp.force_hq_pipeline = aa;
                    let mut sp = stock::Paint::default();
                    sp.set_color_rgba8(217, 41, 153, 191);
                    sp.force_hq_pipeline = aa;
                    assert!(target
                        .fill_path_masked(&path, &wp, window::FillRule::Winding, ts, &compact)
                        .is_ok());
                    reference.fill_path(&path, &sp, stock::FillRule::Winding, ts, Some(&original));
                    drop(target);
                    let expected = crop(reference.data(), width, region, 4);
                    if data != expected {
                        let at = data
                            .iter()
                            .zip(&expected)
                            .position(|(a, b)| a != b)
                            .unwrap();
                        panic!("RGBA width={width} aa={aa} region={region:?} byte={at} actual={} expected={} mask={}",data[at],expected[at],compact.data()[at/4]);
                    }
                    checks += 1;
                    let mut target = window::WindowPixmap::new(
                        &mut data,
                        width,
                        height,
                        r,
                        window::WindowBudget::new(16 * 1024 * 1024),
                    )
                    .unwrap();
                    assert!(target.apply_window_mask(&compact).is_ok());
                    reference.apply_mask(&original);
                    drop(target);
                    let expected = crop(reference.data(), width, region, 4);
                    if data != expected {
                        let at = data
                            .iter()
                            .zip(&expected)
                            .position(|(a, b)| a != b)
                            .unwrap();
                        panic!("RGBA width={width} aa={aa} region={region:?} byte={at} actual={} expected={} mask={}",data[at],expected[at],compact.data()[at/4]);
                    }
                    checks += 1;
                    // Exercise image/pattern shaders and hairline/wide strokes with compact clip input.
                    let mut wi = window::Pixmap::new(7, 5).unwrap();
                    wi.fill(window::Color::from_rgba8(233, 51, 79, 171));
                    let mut si = stock::Pixmap::new(7, 5).unwrap();
                    si.fill(stock::Color::from_rgba8(233, 51, 79, 171));
                    let mut target = window::WindowPixmap::new(
                        &mut data,
                        width,
                        height,
                        r,
                        window::WindowBudget::new(16 * 1024 * 1024),
                    )
                    .unwrap();
                    assert!(target
                        .fill_rect_masked(
                            window::Rect::from_xywh(1.375, 2.125, width as f32, 19.75).unwrap(),
                            &wp,
                            ts,
                            &compact
                        )
                        .is_ok());
                    reference.fill_rect(
                        stock::Rect::from_xywh(1.375, 2.125, width as f32, 19.75).unwrap(),
                        &sp,
                        ts,
                        Some(&original),
                    );
                    for (wq, sq) in [
                        (
                            window::FilterQuality::Nearest,
                            stock::FilterQuality::Nearest,
                        ),
                        (
                            window::FilterQuality::Bilinear,
                            stock::FilterQuality::Bilinear,
                        ),
                        (
                            window::FilterQuality::Bicubic,
                            stock::FilterQuality::Bicubic,
                        ),
                    ] {
                        let wpp = window::PixmapPaint {
                            quality: wq,
                            opacity: 0.83,
                            ..Default::default()
                        };
                        let spp = stock::PixmapPaint {
                            quality: sq,
                            opacity: 0.83,
                            ..Default::default()
                        };
                        for ix in [3, 8189, 16382, 24557] {
                            assert!(target
                                .draw_pixmap_masked(ix, 8, wi.as_ref(), &wpp, ts, &compact)
                                .is_ok());
                            reference.draw_pixmap(ix, 8, si.as_ref(), &spp, ts, Some(&original));
                        }
                    }
                    let mut stroke = window::Stroke::default();
                    stroke.width = if aa { 0.375 } else { 2.125 };
                    assert!(target
                        .stroke_path_masked(&cut, &wp, &stroke, ts, &compact)
                        .is_ok());
                    reference.stroke_path(&cut, &sp, &stroke, ts, Some(&original));
                    drop(target);
                    let expected = crop(reference.data(), width, region, 4);
                    if data != expected {
                        let at = data
                            .iter()
                            .zip(&expected)
                            .position(|(a, b)| a != b)
                            .unwrap();
                        panic!("compact image/stroke width={width} aa={aa} region={region:?} byte={at} actual={} expected={}",data[at],expected[at]);
                    }
                    checks += 1;
                    compact.clear();
                    original.clear();
                    assert_eq!(compact.data(), crop(original.data(), width, region, 1));
                    checks += 1;
                    assert_eq!(compact.data().len(), (region.2 * region.3) as usize);
                }
            }
        }
        println!("EXACT_COMPACT_MASK_COMPARISONS={checks}");
    }
    #[test]
    fn rejects_foreign_mask_windows_without_destination_changes() {
        let r = window::IntRect::from_xywh(3, 2, 7, 5).unwrap();
        let other = window::IntRect::from_xywh(4, 2, 7, 5).unwrap();
        let mut data = [71; 140];
        let foreign_window =
            window::WindowMask::new(20, 10, other, window::WindowBudget::new(16 * 1024 * 1024))
                .unwrap();
        let foreign_canvas =
            window::WindowMask::new(21, 10, r, window::WindowBudget::new(16 * 1024 * 1024))
                .unwrap();
        let path =
            window::PathBuilder::from_rect(window::Rect::from_xywh(0., 0., 20., 10.).unwrap());
        let mut target = window::WindowPixmap::new(
            &mut data,
            20,
            10,
            r,
            window::WindowBudget::new(16 * 1024 * 1024),
        )
        .unwrap();
        for mask in [&foreign_window, &foreign_canvas] {
            assert!(target.apply_window_mask(mask).is_err());
            assert!(target
                .fill_path_masked(
                    &path,
                    &window::Paint::default(),
                    window::FillRule::Winding,
                    window::Transform::identity(),
                    mask
                )
                .is_err());
        }
        drop(target);
        assert_eq!(data, [71; 140]);
        assert!(
            window::WindowMask::new(9, 10, r, window::WindowBudget::new(16 * 1024 * 1024)).is_err()
        );
        assert!(
            window::WindowMask::new(20, 6, r, window::WindowBudget::new(16 * 1024 * 1024)).is_err()
        );
    }

    #[test]
    fn destination_scratch_is_preflighted_and_reused() {
        use window::*;
        let (width, height) = (8191, 25);
        let r = IntRect::from_xywh(3, 2, 17, 19).unwrap();
        let rect = Rect::from_xywh(0., 0., 8191., 25.).unwrap();
        let mut paint = Paint::default();
        paint.anti_alias = false;
        paint.set_color_rgba8(21, 117, 203, 255);
        window_scratch_stats::reset();
        let mut ordinary = Pixmap::new(width, height).unwrap();
        ordinary.fill_rect(rect, &paint, Transform::identity(), None);
        assert_eq!(window_scratch_stats::read(), (0, 0, 0));
        let mut bytes = vec![0; 17 * 19 * 4];
        let mut dst =
            WindowPixmap::new(&mut bytes, width, height, r, WindowBudget::new(1_000_000)).unwrap();
        let rgba = window_scratch_stats::read();
        assert_eq!(rgba, (2, 40955, 40955));
        window_scratch_stats::reset();
        dst.fill_rect(rect, &paint, Transform::identity(), None);
        dst.fill_rect(rect, &paint, Transform::identity(), None);
        assert_eq!(window_scratch_stats::read(), (0, 0, 0));
        let path = PathBuilder::from_rect(rect);
        let mut mask = WindowMask::new(width, height, r, WindowBudget::new(1_000_000)).unwrap();
        let mask_stats = window_scratch_stats::read();
        assert_eq!(mask_stats, (1, 8191, 8191));
        window_scratch_stats::reset();
        mask.fill_path(&path, FillRule::Winding, false, Transform::identity());
        assert!(dst
            .fill_path_masked(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                &mask
            )
            .is_ok());
        assert_eq!(window_scratch_stats::read(), (0, 0, 0));
        println!("PREFLIGHT_RGBA_SCRATCH={rgba:?} PREFLIGHT_MASK_SCRATCH={mask_stats:?} DRAW_SCRATCH_ALLOCS=0");
    }
    #[test]
    fn compact_apply_matches_all_channel_and_mask_products() {
        let r = window::IntRect::from_xywh(0, 0, 256, 256).unwrap();
        let mut compact =
            window::WindowMask::new(256, 256, r, window::WindowBudget::new(16 * 1024 * 1024))
                .unwrap();
        let mut original = stock::Mask::new(256, 256).unwrap();
        let mut reference = stock::Pixmap::new(256, 256).unwrap();
        for alpha in 0u16..256 {
            for channel in 0u16..256 {
                let idx = (alpha * 256 + channel) as usize;
                reference.pixels_mut()[idx] = stock::PremultipliedColorU8::from_rgba(
                    channel as u8,
                    channel as u8,
                    channel as u8,
                    255,
                )
                .unwrap();
                original.data_mut()[idx] = alpha as u8;
                compact.data_mut()[idx] = alpha as u8;
            }
        }
        let mut bytes = reference.data().to_vec();
        assert!(window::WindowPixmap::new(
            &mut bytes,
            256,
            256,
            r,
            window::WindowBudget::new(16 * 1024 * 1024)
        )
        .unwrap()
        .apply_window_mask(&compact)
        .is_ok());
        reference.apply_mask(&original);
        assert_eq!(bytes, reference.data());
        println!("EXACT_MASK_CHANNEL_PRODUCTS=65536");
    }
    macro_rules! blend_scene {
        ($name:ident,$skia:ident) => {
            fn $name(
                region: Option<(u32, u32, u32, u32)>,
                mode: usize,
                hq: bool,
                gradient: bool,
                aa: bool,
                alpha: u8,
                masked: bool,
            ) -> Vec<u8> {
                use $skia::*;
                let (width, height) = (8192, 9);
                let (x, y, w, h) = region.unwrap_or((0, 0, width, height));
                let mut full = Pixmap::new(width, height).unwrap();
                full.fill(Color::from_rgba8(31, 137, 219, 255));
                let mut data = crop(full.data(), width, (x, y, w, h), 4);
                let mut paint = Paint::default();
                paint.force_hq_pipeline = hq;
                paint.anti_alias = aa;
                paint.set_color_rgba8(239, 71, 127, alpha);
                let mut mask = Mask::new(width, height).unwrap();
                for (i, v) in mask.data_mut().iter_mut().enumerate() {
                    *v = ((i * 17 + 37) % 256) as u8;
                }
                let mask = if masked { Some(&mask) } else { None };
                paint.blend_mode = [
                    BlendMode::Clear,
                    BlendMode::Source,
                    BlendMode::Destination,
                    BlendMode::SourceOver,
                    BlendMode::DestinationOver,
                    BlendMode::SourceIn,
                    BlendMode::DestinationIn,
                    BlendMode::SourceOut,
                    BlendMode::DestinationOut,
                    BlendMode::SourceAtop,
                    BlendMode::DestinationAtop,
                    BlendMode::Xor,
                    BlendMode::Plus,
                    BlendMode::Modulate,
                    BlendMode::Screen,
                    BlendMode::Overlay,
                    BlendMode::Darken,
                    BlendMode::Lighten,
                    BlendMode::ColorDodge,
                    BlendMode::ColorBurn,
                    BlendMode::HardLight,
                    BlendMode::SoftLight,
                    BlendMode::Difference,
                    BlendMode::Exclusion,
                    BlendMode::Multiply,
                    BlendMode::Hue,
                    BlendMode::Saturation,
                    BlendMode::Color,
                    BlendMode::Luminosity,
                ][mode];
                if gradient {
                    paint.shader = LinearGradient::new(
                        Point::from_xy(0.25, 0.375),
                        Point::from_xy(8191.75, 8.625),
                        vec![
                            GradientStop::new(0.0, Color::from_rgba8(213, 17, 71, alpha)),
                            GradientStop::new(1.0, Color::from_rgba8(23, 239, 103, alpha)),
                        ],
                        SpreadMode::Pad,
                        Transform::identity(),
                    )
                    .unwrap();
                }
                macro_rules! draw {
                    ($dst:expr) => {{
                        $dst.fill_rect(
                            Rect::from_xywh(0.375, 0.625, 8191.25, 7.75).unwrap(),
                            &paint,
                            Transform::identity(),
                            mask,
                        );
                        let path = PathBuilder::from_rect(
                            Rect::from_xywh(1.125, 1.375, 8190.25, 5.25).unwrap(),
                        );
                        $dst.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::from_translate(0.1875, -0.3125),
                            mask,
                        );
                    }};
                }
                if region.is_some() {
                    window_draw!($skia, data, width, height, x, y, w, h, draw);
                } else {
                    draw!(&mut full);
                    data = full.data().to_vec();
                }
                data
            }
        };
    }
    blend_scene!(blend_stock, stock);
    blend_scene!(blend_window, window);
    #[test]
    fn clear_non_aa_unmasked_matches_stock_crop() {
        for gradient in [false, true] {
            for hq in [false, true] {
                let r = (3, 1, 19, 7);
                let expected = crop(
                    &blend_stock(None, 0, hq, gradient, false, 173, false),
                    8192,
                    r,
                    4,
                );
                let actual = blend_window(Some(r), 0, hq, gradient, false, 173, false);
                if actual != expected {
                    let at = actual
                        .iter()
                        .zip(&expected)
                        .position(|(a, b)| a != b)
                        .unwrap();
                    panic!(
                        "CLEAR hq={hq} gradient={gradient} byte={at} actual={} expected={}",
                        actual[at], expected[at]
                    );
                }
            }
        }
    }
    #[test]
    fn all_blend_modes_match_stock_crop() {
        let mut checks = 0;
        for mode in 0..29 {
            for gradient in [false, true] {
                for hq in [false, true] {
                    for aa in [false, true] {
                        for alpha in [0, 173, 255] {
                            for masked in [false, true] {
                                let full = blend_stock(None, mode, hq, gradient, aa, alpha, masked);
                                for r in [(0, 0, 8192, 9), (3, 1, 19, 7), (8187, 1, 5, 7)] {
                                    let expected = crop(&full, 8192, r, 4);
                                    let actual = blend_window(
                                        Some(r),
                                        mode,
                                        hq,
                                        gradient,
                                        aa,
                                        alpha,
                                        masked,
                                    );
                                    if actual != expected {
                                        let at = actual
                                            .iter()
                                            .zip(&expected)
                                            .position(|(a, b)| a != b)
                                            .unwrap();
                                        panic!("BLEND mode={mode} hq={hq} gradient={gradient} aa={aa} alpha={alpha} masked={masked} r={r:?} byte={at} actual={} expected={}",actual[at],expected[at]);
                                    }
                                    checks += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        println!("EXACT_ALL_BLEND_COMPARISONS={checks}");
    }

    #[test]
    fn budgets_and_reserve_failures_leave_retained_storage_unchanged() {
        use window::*;
        let r = IntRect::from_xywh(3, 2, 7, 5).unwrap();
        let mut bytes = [71; 140];
        let expected = 140 + 20 * 5;
        assert_eq!(WindowPixmap::required_bytes(20, 10, r), Ok(expected));
        assert_eq!(
            WindowPixmap::new(&mut bytes, 20, 10, r, WindowBudget::new(expected - 1)).err(),
            Some(WindowError::BudgetExceeded {
                required: expected,
                limit: expected - 1
            })
        );
        assert_eq!(bytes, [71; 140]);
        for fail_after in [0, 1] {
            window_scratch_stats::fail_allocation_after(fail_after);
            assert_eq!(
                WindowPixmap::new(&mut bytes, 20, 10, r, WindowBudget::new(expected)).err(),
                Some(WindowError::AllocationFailed)
            );
            assert_eq!(bytes, [71; 140]);
        }
        let mask_bytes = 35 + 20;
        assert_eq!(WindowMask::required_bytes(20, 10, r), Ok(mask_bytes));
        assert_eq!(
            WindowMask::new(20, 10, r, WindowBudget::new(mask_bytes - 1)).err(),
            Some(WindowError::BudgetExceeded {
                required: mask_bytes,
                limit: mask_bytes - 1
            })
        );
        for fail_after in [0, 1] {
            window_scratch_stats::fail_allocation_after(fail_after);
            assert_eq!(
                WindowMask::new(20, 10, r, WindowBudget::new(mask_bytes)).err(),
                Some(WindowError::AllocationFailed)
            );
        }
        let path = PathBuilder::from_rect(Rect::from_xywh(5.375, 4.625, 3.25, 8.125).unwrap());
        let mut limited = WindowMask::new(20, 10, r, WindowBudget::new(mask_bytes)).unwrap();
        limited.data_mut().fill(173);
        let before = limited.data().to_vec();
        assert_eq!(
            limited.intersect_path(&path, FillRule::Winding, true, Transform::identity()),
            Err(WindowError::BudgetExceeded {
                required: mask_bytes * 2,
                limit: mask_bytes
            })
        );
        assert_eq!(limited.data(), before);
        let mut mask = WindowMask::new(20, 10, r, WindowBudget::new(mask_bytes * 2)).unwrap();
        mask.data_mut().fill(173);
        for fail_after in [0, 1] {
            window_scratch_stats::fail_allocation_after(fail_after);
            assert_eq!(
                mask.intersect_path(&path, FillRule::Winding, true, Transform::identity()),
                Err(WindowError::AllocationFailed)
            );
            assert_eq!(mask.data(), before);
        }
        assert!(mask
            .intersect_path(&path, FillRule::Winding, true, Transform::identity())
            .is_ok());
        assert_ne!(mask.data(), before);
        println!("PREFLIGHT_FAILURE_CONTROLS=9 NO_WRITE_ON_FAILURE=true");
    }
}
