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
fn sparse_texture_repeat_space_and_tinted_image_preserve_native_pixels() {
    let images: DecodedAssets = [("tile".into(), decoded())].into_iter().collect();
    let region = ((0., 0., 20., 20.), (0., 0., 2., 2.));
    for (step, image) in [(2., true), (3., false), (0., false)] {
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
        paint_tiles(&mut full, &tile, &p, &images, Transform::identity());
        let mut window = target(1024 * 1024);
        assert!(paint_windowed_tiles(
            &mut window,
            &p,
            &images,
            region,
            Transform::identity(),
            400
        ));
        let actual = window.finish().unwrap();
        let expected: Vec<_> = (4..10)
            .flat_map(|y| {
                let start = (y * 20 + 3) * 4;
                full.data()[start..start + 20].iter().copied()
            })
            .collect();
        assert_eq!(actual, expected, "step {step}, image {image}");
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
