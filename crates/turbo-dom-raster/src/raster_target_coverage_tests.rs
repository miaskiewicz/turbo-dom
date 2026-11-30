//! Independent budget, source-provenance, failure and mask-coordinate controls.
use super::*;
use turbo_dom_layout::layout::value::BorderEdges;
use turbo_dom_layout::{BorderRadii, Fragment, FragmentContent, NodeId};

fn bounds() -> IntRect {
    IntRect::from_xywh(10, 10, 2, 2).unwrap()
}
fn target(limit: usize) -> WindowTarget {
    WindowTarget::new(64, 64, bounds(), limit).unwrap()
}
fn shape() -> Path {
    tiny_skia::PathBuilder::from_rect(Rect::from_xywh(8., 8., 6., 6.).unwrap())
}
fn fragment(width: f32) -> Fragment {
    Fragment::new(
        NodeId(0),
        0.,
        0.,
        width,
        2.,
        FragmentContent::Box {
            background: None,
            border: BorderEdges::default(),
            border_radius: BorderRadii::ZERO,
            shadow: None,
            gradient: None,
            transform: None,
        },
    )
}
struct ScratchFailure;
impl ScratchFailure {
    fn after(n: usize) -> Self {
        tiny_skia::window_scratch_stats::fail_current_thread_allocation_after(n);
        Self
    }
}
impl Drop for ScratchFailure {
    fn drop(&mut self) {
        tiny_skia::window_scratch_stats::fail_current_thread_allocation_after(usize::MAX);
    }
}
fn image_spec() -> tiny_skia::SparseSourceSpec {
    tiny_skia::SparseSourceSpec::Image(
        tiny_skia::ImageWindowSpec::new(
            tiny_skia::IntSize::from_wh(16, 16).unwrap(),
            (0, 0),
            Transform::identity(),
            tiny_skia::FilterQuality::Nearest,
        )
        .unwrap(),
    )
}
fn capture(target: &mut WindowTarget, area: IntRect) -> Option<(Pixmap, Reservation)> {
    let lease = target.reserve_scratch(
        area.width() as usize * area.height() as usize * 4,
        AllocationStage::ImageSource,
    )?;
    let mut image = Pixmap::new(area.width(), area.height()).unwrap();
    image.fill(tiny_skia::Color::WHITE);
    Some((image, lease))
}

#[test]
fn legacy_full_target_hooks_and_zero_area_culling_preserve_paint() {
    let mut full = Pixmap::new(4, 4).unwrap();
    assert!(full
        .reserve_scratch(usize::MAX, AllocationStage::ImageScratch)
        .is_some());
    full.record_extra_requested(0, AllocationStage::ImageScratch);
    assert!(!full.cull_own_box(&fragment(2.), Transform::identity(), false));
    let mut window = target(65536);
    assert!(!window.cull_own_box(&fragment(0.), Transform::identity(), false));
    assert_eq!(window.allocations().unknown_geometry, 1);
}
#[test]
fn retained_alpha_matches_full_mask_at_nonzero_bounds_and_refuses_outside_reads() {
    let area = IntRect::from_xywh(8, 8, 6, 6).unwrap();
    let mut window = target(65536);
    let mut full = Pixmap::new(64, 64).unwrap();
    let compact = window
        .alpha_mask(area, &shape(), FillRule::Winding, Transform::identity())
        .unwrap();
    let original = RasterTarget::alpha_mask(
        &mut full,
        area,
        &shape(),
        FillRule::Winding,
        Transform::identity(),
    )
    .unwrap();
    for y in 2..4 {
        for x in 2..4 {
            assert_eq!(compact.alpha(x, y), AlphaCoverage::alpha(&original, x, y));
        }
    }
    for (x, y) in [(1, 2), (4, 2), (2, 1), (2, 4)] {
        assert_eq!(compact.alpha(x, y), 0);
    }
    drop(compact);
    assert_eq!(window.allocations().live_bytes, 16);
    assert!(window
        .alpha_mask(
            IntRect::from_xywh(40, 40, 2, 2).unwrap(),
            &shape(),
            FillRule::Winding,
            Transform::identity()
        )
        .is_none());
    window.finish().unwrap();
}
#[test]
fn alpha_budget_and_native_allocation_failures_are_explicit_and_release_leases() {
    let area = IntRect::from_xywh(8, 8, 6, 6).unwrap();
    let mut low = target(20);
    assert!(low
        .alpha_mask(area, &shape(), FillRule::Winding, Transform::identity())
        .is_none());
    assert!(low.finish().is_err());
    let mut native = target(65536);
    let _fault = ScratchFailure::after(0);
    assert!(native
        .alpha_mask(area, &shape(), FillRule::Winding, Transform::identity())
        .is_none());
    assert_eq!(native.allocations().live_bytes, 16);
    assert!(native.finish().is_err());
}
#[test]
fn raster_row_budget_and_native_reserve_failures_do_not_draw() {
    let mut low = target(16);
    low.raster(|_| panic!("rows must be admitted first"));
    assert!(low.finish().is_err());
    let mut native = target(65536);
    let _fault = ScratchFailure::after(0);
    native.raster(|_| panic!("allocation failure must precede draw"));
    assert!(native.finish().is_err());
}
#[test]
fn sticky_refusal_stops_all_later_backend_work() {
    let mut window = target(65536);
    window.refuse("unsupported test capability");
    window.raster(|_| panic!("sticky failure must not draw"));
    assert!(window
        .plan_source::<()>(|_, _| panic!("sticky failure must not plan"))
        .is_none());
    assert!(window.draw_captured_source(image_spec(), |_, _| panic!(
        "sticky failure must not generate"
    )));
    assert!(window
        .finish()
        .unwrap_err()
        .contains("unsupported test capability"));
}
#[test]
fn layer_planning_budget_and_backend_failures_precede_child_paint() {
    let mut low = target(500);
    low.paint_layer(
        IntRect::from_xywh(0, 0, 64, 64).unwrap(),
        1.,
        BlendMode::SourceOver,
        |_| panic!("replay must be admitted"),
    );
    assert!(low.finish().is_err());
    let mut native = target(65536);
    let _fault = ScratchFailure::after(2);
    native.paint_layer(
        IntRect::from_xywh(0, 0, 64, 64).unwrap(),
        1.,
        BlendMode::SourceOver,
        |_| panic!("failed plan must not paint"),
    );
    assert!(native.finish().is_err());
}
#[test]
fn generated_sources_distinguish_missing_pixels_from_errors_and_foreign_backing() {
    let mut missing = target(65536);
    assert!(!missing.draw_captured_source(image_spec(), |_, _| None));
    assert_eq!(missing.allocations().live_bytes, 16);
    missing.finish().unwrap();
    let mut wrong = target(65536);
    assert!(
        wrong.draw_captured_source(image_spec(), |target, _| capture(
            target,
            IntRect::from_xywh(0, 0, 1, 2).unwrap()
        ))
    );
    assert!(wrong.finish().unwrap_err().contains("foreign capture"));
}
#[test]
fn changed_destination_context_rejects_the_frozen_sparse_plan_before_writes() {
    let mut window = target(65536);
    assert!(window.draw_captured_source(image_spec(), |target, area| {
        *target = WindowTarget::new(65, 64, bounds(), 65536).unwrap();
        target.data_mut().fill(37);
        capture(target, area)
    }));
    assert!(window.data.iter().all(|v| *v == 37));
    assert!(window.finish().unwrap_err().contains("ForeignSource"));
}
#[test]
fn capture_rejects_invalid_geometry_child_errors_and_changed_source_shape() {
    let mut bad = target(65536);
    assert!(bad
        .capture_region((0, 0), bounds(), |_| panic!("invalid geometry cannot draw"))
        .is_none());
    assert!(bad.finish().is_err());
    let mut failed = target(65536);
    assert!(failed
        .capture_region((64, 64), bounds(), |child| child
            .refuse("unsupported child"))
        .is_none());
    assert_eq!(failed.allocations().live_bytes, 16);
    assert!(failed.finish().is_err());
    let mut changed = target(65536);
    assert!(changed
        .capture_region((64, 64), bounds(), |child| *child = WindowTarget::new(
            64,
            64,
            IntRect::from_xywh(0, 0, 3, 3).unwrap(),
            65536
        )
        .unwrap())
        .is_none());
    assert!(changed.finish().unwrap_err().contains("storage is invalid"));
}
#[test]
fn child_refusal_and_foreign_layer_source_cannot_be_committed() {
    let area = IntRect::from_xywh(0, 0, 64, 64).unwrap();
    let mut failed = target(65536);
    failed.paint_layer(area, 1., BlendMode::SourceOver, |child| {
        child.refuse("unsupported child");
    });
    assert_eq!(failed.allocations().live_bytes, 16);
    assert!(failed.finish().is_err());
    let mut foreign = target(65536);
    foreign.paint_layer(area, 1., BlendMode::SourceOver, |child| {
        *child = WindowTarget::new(65, 64, bounds(), 65536).unwrap();
    });
    assert!(foreign.finish().unwrap_err().contains("ForeignSource"));
}
#[test]
fn sparse_unsupported_quality_and_nohit_keep_original_admission() {
    let bad = tiny_skia::SparseSourceSpec::Rectangle {
        source: tiny_skia::IntSize::from_wh(16, 16).unwrap(),
        rect: Rect::from_xywh(0., 0., 64., 64.).unwrap(),
        source_transform: Transform::identity(),
        transform: Transform::identity(),
        quality: tiny_skia::FilterQuality::Bicubic,
        spread: tiny_skia::SpreadMode::Pad,
        anti_alias: false,
    };
    let mut refused = target(65536);
    assert!(
        refused.draw_captured_source(bad, |_, _| panic!("unsupported protocol must not generate"))
    );
    assert!(refused.finish().unwrap_err().contains("UnsupportedQuality"));
    let outside = tiny_skia::SparseSourceSpec::Image(
        tiny_skia::ImageWindowSpec::new(
            tiny_skia::IntSize::from_wh(2, 2).unwrap(),
            (40, 40),
            Transform::identity(),
            tiny_skia::FilterQuality::Nearest,
        )
        .unwrap(),
    );
    let mut nohit = target(65536);
    assert!(nohit.draw_captured_source(outside, |_, _| panic!("nohit must not generate")));
    assert_eq!(nohit.allocations().source_plan_no_hit, 1);
    nohit.finish().unwrap();
}
#[test]
fn window_image_dispatch_and_path_mask_match_the_full_native_reference() {
    let mut source = Pixmap::new(16, 16).unwrap();
    source.fill(tiny_skia::Color::from_rgba8(71, 53, 211, 137));
    let mut full = Pixmap::new(64, 64).unwrap();
    let mut window = target(65536);
    full.draw_pixmap(
        0,
        0,
        source.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    window.draw_image(
        0,
        0,
        source.as_ref(),
        PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    for y in 0..2 {
        for x in 0..2 {
            assert_eq!(
                &window.data[((y * 2 + x) * 4)..((y * 2 + x + 1) * 4)],
                &full.data()[(((y + 10) * 64 + x + 10) * 4)..(((y + 10) * 64 + x + 11) * 4)]
            );
        }
    }
    window.apply_path(&shape(), FillRule::Winding, Transform::identity(), true);
    window.finish().unwrap();
}
#[test]
fn path_mask_reservation_and_native_allocation_errors_are_explicit() {
    let mut low = target(16);
    low.apply_path(&shape(), FillRule::Winding, Transform::identity(), false);
    assert!(low.finish().is_err());
    let mut native = target(65536);
    let _fault = ScratchFailure::after(0);
    native.apply_path(&shape(), FillRule::Winding, Transform::identity(), false);
    assert!(native.finish().is_err());
}
#[test]
fn exact_planning_budget_receipt_rejects_insufficient_aggregate_space() {
    let mut window = target(500);
    let cost = window
        .raster_step(|native| native.source_planning_cost().unwrap())
        .unwrap();
    let before = window.allocations();
    assert!(window.account.record_planning(cost, 0).is_err());
    assert_eq!(window.allocations(), before);
}
#[test]
fn source_work_counter_overflows_are_refused_without_wrapping() {
    let mut cumulative = target(65536);
    cumulative.account.0.borrow_mut().stats.cumulative_bytes = u64::MAX;
    cumulative.record_extra_requested(1, AllocationStage::ImageScratch);
    assert!(cumulative.finish().unwrap_err().contains("cumulative work"));
    let mut stage = target(65536);
    stage.account.0.borrow_mut().stats.image_scratch_bytes = u64::MAX;
    stage.record_extra_requested(1, AllocationStage::ImageScratch);
    assert!(stage.finish().unwrap_err().contains("stage work"));
}
#[test]
fn allocation_and_planning_counter_failures_are_transactional() {
    for field in [false, true] {
        let window = target(65536);
        {
            let mut ledger = window.account.0.borrow_mut();
            if field {
                ledger.stats.image_source_bytes = u64::MAX;
            } else {
                ledger.stats.cumulative_bytes = u64::MAX;
            }
        }
        let before = window.allocations();
        assert!(window
            .account
            .reserve(1, AllocationStage::ImageSource)
            .is_err());
        assert_eq!(window.allocations(), before);
    }
    let mut window = target(65536);
    let cost = window
        .raster_step(|native| native.source_planning_cost().unwrap())
        .unwrap();
    window.account.0.borrow_mut().stats.cumulative_bytes = u64::MAX;
    let before = window.allocations();
    assert!(window.account.record_planning(cost, 0).is_err());
    assert_eq!(window.allocations(), before);
}

#[test]
fn injected_native_failure_cannot_escape_to_another_test_thread() {
    let _failure = ScratchFailure::after(0);
    std::thread::spawn(|| {
        let mut other = target(65536);
        other.raster(|_| ());
        assert!(other.finish().is_ok());
    })
    .join()
    .unwrap();
    let mut same = target(65536);
    same.raster(|_| ());
    assert!(same.finish().unwrap_err().contains("region raster:"));
}
