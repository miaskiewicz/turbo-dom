use super::*;
use crate::image_paint::DecodedImage;
use crate::raster_target::WindowTarget;
use turbo_dom_layout::image::{Intrinsic, Orientation};
use turbo_dom_layout::{ImagePlacement, NodeId};

fn decoded() -> DecodedImage {
    DecodedImage {
        width: 2,
        height: 2,
        rgba: vec![
            255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 255, 255, 0, 255,
        ],
        intrinsic: Intrinsic::new(2, 2, false),
        placeholder: false,
    }
}
fn placement(tint: Option<Rgba>) -> ImagePlacement {
    ImagePlacement {
        name: "tile".into(),
        intrinsic_w: 2,
        intrinsic_h: 2,
        has_alpha: true,
        tint,
        orientation: Orientation::IDENTITY,
    }
}
fn pattern(step: f32, image: bool) -> TilePattern {
    TilePattern {
        tile: Box::new(if image {
            FragmentContent::Image(placement(Some(Rgba::new(31, 127, 211, 191))))
        } else {
            FragmentContent::Box {
                background: Some(Rgba::new(127, 31, 211, 191)),
                border: BorderEdges::default(),
                border_radius: BorderRadii::ZERO,
                shadow: None,
                gradient: None,
                transform: None,
            }
        }),
        x: 0.,
        y: 0.,
        tile_width: 2.,
        tile_height: 2.,
        step_x: step,
        step_y: step,
    }
}
fn target(limit: usize) -> WindowTarget {
    WindowTarget::new(20, 20, IntRect::from_xywh(3, 4, 5, 6).unwrap(), limit).unwrap()
}

#[test]
fn sparse_texture_repeat_axes_and_scaled_cell_preserve_geometry() {
    let images = DecodedAssets::new();
    for (x, y) in [(0., 2.), (2., 0.), (0., 0.)] {
        let mut p = pattern(2., false);
        p.step_x = x;
        p.step_y = y;
        let g = repeated_texture_geometry(&p, &images, Transform::identity()).unwrap();
        assert_eq!(g.repeats, (x > 0., y > 0.));
    }
    let cell = TileCell {
        origin: (3., 4.),
        size: (4., 5.),
        repeats: (true, false),
    };
    let g = cell_texture_geometry(&cell, Transform::from_scale(2., 2.), 80).unwrap();
    assert_eq!(g.size, (8, 10));
    assert_eq!(g.at, Transform::from_scale(2., 2.));
}

#[test]
fn sparse_texture_canvas_budget_counts_pixels_not_side_lengths() {
    let mut p = pattern(3., false);
    p.tile_width = 3.;
    p.tile_height = 2.;
    p.step_y = 2.;
    let images = DecodedAssets::new();
    let region = ((0., 0., 20., 20.), (0., 0., 3., 2.));
    let mut window = target(1 << 20);
    assert!(!paint_windowed_tiles(
        &mut window,
        &p,
        &images,
        region,
        Transform::identity(),
        5
    ));
    assert!(paint_windowed_tiles(
        &mut window,
        &p,
        &images,
        region,
        Transform::identity(),
        6
    ));
    assert!(window.finish().unwrap().iter().any(|&v| v != 0));
}

#[test]
fn rounded_overflow_clips_children_even_when_inside_its_square_bounds() {
    let mut root = Fragment::new(
        NodeId(0),
        0.,
        0.,
        20.,
        20.,
        pattern(0., false).tile.as_ref().clone(),
    );
    root.overflow_clip = Some(OverflowClip {
        x: 0.,
        y: 0.,
        width: 20.,
        height: 20.,
        radii: BorderRadii::uniform(10.),
    });
    root.children.push(Fragment::new(
        NodeId(1),
        0.,
        0.,
        20.,
        20.,
        pattern(0., false).tile.as_ref().clone(),
    ));
    let mut pixels = Pixmap::new(20, 20).unwrap();
    paint_children(
        &mut pixels,
        &PaintNode::new(&root),
        &DecodedAssets::new(),
        Transform::identity(),
    );
    assert_eq!(pixels.pixel(0, 0).unwrap().alpha(), 0);
    assert!(pixels.pixel(10, 10).unwrap().alpha() > 0);
}

#[test]
fn sparse_texture_repeat_space_and_tinted_image_preserve_native_pixels() {
    let images: DecodedAssets = [("tile".into(), decoded())].into_iter().collect();
    let region = ((0., 0., 20., 20.), (0., 0., 2., 2.));
    for (step, image) in [(2., true), (3., false), (0., false)] {
        for xf in [
            Transform::identity(),
            Transform::from_scale(1.5, 1.5),
            Transform::from_rotate_at(17., 10., 10.),
        ] {
            let p = pattern(step, image);
            let mut full = Pixmap::new(20, 20).unwrap();
            let tile = Fragment::new(
                NodeId(0),
                0.,
                0.,
                20.,
                20.,
                FragmentContent::Tiles(p.clone()),
            );
            paint_tiles(&mut full, &tile, &p, &images, xf);
            for (left, top) in [(3, 4), (0, 7), (7, 0)] {
                let mut window = WindowTarget::new(
                    20,
                    20,
                    IntRect::from_xywh(left, top, 5, 6).unwrap(),
                    1024 * 1024,
                )
                .unwrap();
                assert!(paint_windowed_tiles(
                    &mut window,
                    &p,
                    &images,
                    region,
                    xf,
                    400
                ));
                let actual = window.finish().unwrap();
                let expected: Vec<_> = (top..top + 6)
                    .flat_map(|y| {
                        let start = ((y * 20 + left) * 4) as usize;
                        full.data()[start..start + 20].iter().copied()
                    })
                    .collect();
                assert_eq!(
                    actual, expected,
                    "step {step}, image {image}, transform {xf:?}, region {left}/{top}"
                );
            }
        }
    }
}

#[test]
fn sparse_texture_geometry_declines_missing_oversized_and_empty_sources() {
    let images: DecodedAssets = [("tile".into(), decoded())].into_iter().collect();
    let cell = TileCell {
        origin: (3., 4.),
        size: (4., 5.),
        repeats: (true, false),
    };
    let geometry = cell_texture_geometry(&cell, Transform::from_scale(2., 2.), 20).unwrap();
    assert_eq!(geometry.size, (4, 5));
    assert_eq!(geometry.origin, cell.origin);
    assert!(cell_texture_geometry(&cell, Transform::identity(), 19).is_none());
    let p = pattern(2., true);
    let g = repeated_texture_geometry(&p, &images, Transform::from_scale(3., 3.)).unwrap();
    assert_eq!(
        g.size,
        (2, 2),
        "use source resolution, not enlarged CSS texture"
    );
    let region = ((0., 0., 20., 20.), (0., 0., 2., 2.));
    let mut window = target(1 << 20);
    assert!(!paint_windowed_tiles(
        &mut window,
        &p,
        &DecodedAssets::new(),
        region,
        Transform::identity(),
        400
    ));
    assert!(!paint_windowed_tiles(
        &mut window,
        &p,
        &images,
        region,
        Transform::identity(),
        3
    ));
    let spaced = pattern(3., false);
    assert!(!paint_windowed_tiles(
        &mut window,
        &spaced,
        &images,
        region,
        Transform::identity(),
        1
    ));
    let mut zero = p.clone();
    zero.tile_width = 0.;
    zero.step_x = 0.;
    assert!(!paint_windowed_tiles(
        &mut window,
        &zero,
        &images,
        region,
        Transform::identity(),
        400
    ));
    assert!(paint_windowed_tiles(
        &mut window,
        &p,
        &images,
        ((0., 0., -1., 0.), region.1),
        Transform::identity(),
        400
    ));
    assert!(window.finish().unwrap().iter().all(|&b| b == 0));
}

#[test]
fn sparse_image_refusals_preserve_budget_and_placeholder_contracts() {
    let p = placement(None);
    let f = Fragment::new(
        NodeId(0),
        0.,
        0.,
        20.,
        20.,
        FragmentContent::Image(p.clone()),
    );
    let image = decoded();
    let mut window = target(1 << 20);
    paint_windowed_image(
        &mut window,
        &f,
        &p,
        &image,
        ((i32::MAX as u32, 1), (0, 0, i32::MAX as u32, 1)),
        Transform::identity(),
        Transform::identity(),
    );
    assert!(window.finish().unwrap_err().contains("source geometry"));
    let mut window = target(1 << 20);
    assert!(resampled_capture(
        &mut window,
        &image,
        Orientation::IDENTITY,
        (2, 2),
        (2, 0, 1, 1),
        None
    )
    .is_none());
    assert!(window.finish().unwrap_err().contains("payload"));
    let mut empty = decoded();
    empty.width = 0;
    let mut window = target(1 << 20);
    assert!(resampled_capture(
        &mut window,
        &empty,
        Orientation::IDENTITY,
        (2, 2),
        (0, 0, 1, 1),
        None
    )
    .is_none());
    assert!(window.finish().is_ok());
    // A nonidentity oriented read validates its backing even after geometry
    // admission; malformed decoded storage must poison the capture, not paint.
    let mut broken = decoded();
    broken.rgba.clear();
    let mut window = target(1 << 20);
    assert!(resampled_capture(
        &mut window,
        &broken,
        Orientation::from_exif(6),
        (2, 2),
        (0, 0, 1, 1),
        None
    )
    .is_none());
    assert!(window.finish().unwrap_err().contains("resampling failed"));
    let mut placeholder = decoded();
    placeholder.width = 0;
    placeholder.placeholder = true;
    let mut window = target(1 << 20);
    paint_windowed_image(
        &mut window,
        &f,
        &p,
        &placeholder,
        ((2, 2), (0, 0, 2, 2)),
        Transform::from_scale(10., 10.),
        Transform::identity(),
    );
    let pixels = window.finish().unwrap();
    assert!(pixels
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| *p == [220, 220, 220, 255]));
}

#[test]
fn shadow_row_checks_geometry_after_budget_admission() {
    let mut window = target(1024);
    assert!(shadow_capture_row(&mut window, 0).is_none());
    assert_eq!(
        window.allocations().live_bytes,
        120,
        "failed row releases its reservation"
    );
    assert!(window
        .finish()
        .unwrap_err()
        .contains("shadow capture allocation failed"));
    let mut window = target(120);
    assert!(shadow_capture_row(&mut window, 10).is_none());
    assert_eq!(window.allocations().image_source_bytes, 0);
    assert!(window.finish().unwrap_err().contains("budget"));
    let mut window = target(160);
    let (row, reservation) = shadow_capture_row(&mut window, 10).unwrap();
    assert_eq!((row.width(), row.height()), (10, 1));
    assert!(row.data().iter().all(|&b| b == 0));
    assert_eq!(window.allocations().live_bytes, 160);
    assert_eq!(window.allocations().image_source_bytes, 40);
    drop(reservation);
    assert_eq!(window.allocations().live_bytes, 120);
    assert!(
        window.finish().is_ok(),
        "a fresh admitted row still succeeds"
    );
}

#[test]
fn sparse_image_placeholder_flag_does_not_replace_a_successful_capture() {
    let p = placement(None);
    let f = Fragment::new(
        NodeId(0),
        0.,
        0.,
        20.,
        20.,
        FragmentContent::Image(p.clone()),
    );
    let mut expected = None;
    for placeholder in [false, true] {
        let mut image = decoded();
        image.placeholder = placeholder;
        let mut window = target(1 << 20);
        paint_windowed_image(
            &mut window,
            &f,
            &p,
            &image,
            ((2, 2), (0, 0, 2, 2)),
            Transform::from_scale(10., 10.),
            Transform::identity(),
        );
        let pixels = window.finish().unwrap();
        if let Some(expected) = &expected {
            assert_eq!(
                &pixels, expected,
                "decoded pixels take precedence over placeholder state"
            );
        } else {
            assert!(pixels.iter().any(|&v| v != 0));
            expected = Some(pixels);
        }
    }
}

#[test]
fn image_resampling_reports_each_scratch_request_once() {
    let image = decoded();
    let size = (7, 5);
    let crop = (1, 1, 3, 3);
    let payload = crate::image_paint::scaled_window_payload((2, 2), size, crop).unwrap();
    assert!(payload.cumulative_scratch > payload.scratch);
    let mut window = target(1 << 20);
    let (pixels, reservation) =
        resampled_capture(&mut window, &image, Orientation::IDENTITY, size, crop, None).unwrap();
    assert_eq!(
        window.allocations().image_scratch_bytes,
        payload.cumulative_scratch as u64
    );
    assert_eq!((pixels.width(), pixels.height()), (3, 3));
    drop(reservation);
    assert!(window.finish().is_ok());
}

#[test]
fn blurred_shadow_reports_all_six_box_pass_scratch_requests() {
    let s = Silhouette {
        x: 0.,
        y: 0.,
        width: 20.,
        height: 20.,
        radii: BorderRadii::ZERO,
        color: Rgba::new(31, 63, 127, 255),
    };
    let mut window =
        WindowTarget::new(20, 20, IntRect::from_xywh(5, 5, 1, 1).unwrap(), 1 << 20).unwrap();
    paint_windowed_shadow(
        &mut window,
        &s,
        1,
        Transform::identity(),
        (0, 0, 0, 2),
        (0, 0, 20, 20),
        (0, 0, 20, 20),
    );
    // One demanded pixel needs a 5x5 apron. Three horizontal and three
    // vertical passes each request one 5-pixel RGBA row (6 * 5 * 4).
    assert_eq!(window.allocations().image_scratch_bytes, 120);
    assert!(window.finish().unwrap().iter().any(|&v| v != 0));
}
