use super::*;

fn scene() -> PreparedScene {
    let canvas = CanvasDescriptor {
        width: 32,
        height: 32,
        scale: 1.0,
        background: Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
    };
    let scene = PreparedPaintScene::from_html(
        "<body style='margin:0;background:red'></body>",
        "",
        crate::Viewport {
            width: 32,
            height: 32,
        },
        &crate::ImageAssets::new(),
        &crate::ScreenshotOptions::default(),
    )
    .unwrap();
    PreparedScene::new(&SceneOwner::new(), Rc::new(scene), canvas).unwrap()
}

#[test]
fn revision_exhaustion_and_postpaint_cancellation_are_atomic() {
    let mut renderer = RetainedRenderer::new(RetainedRenderConfig::default()).unwrap();
    let next = scene();
    let owner = next.owner.clone();
    let source = next.scene.clone();
    let canvas = next.canvas;
    renderer.present(next, &UpdateRequest::default()).unwrap();
    let pixels = renderer.frame.as_ref().unwrap().pixels.clone();
    renderer.frame.as_mut().unwrap().revision.generation = u64::MAX;
    let request = UpdateRequest {
        expected_base: renderer.revision(),
        ..Default::default()
    };
    let next = PreparedScene::new(&owner, source.clone(), canvas).unwrap();
    assert!(matches!(
        renderer.present(next, &request),
        Err(RenderError::RevisionExhausted)
    ));
    renderer.frame.as_mut().unwrap().revision.generation = 1;
    let revision = renderer.revision();
    let next = PreparedScene::new(&owner, source, canvas).unwrap();
    let bounds = vec![DevicePixelRect {
        x: 0,
        y: 0,
        width: 32,
        height: 32,
    }];
    let mut stats = RenderWorkStats::default();
    let request = UpdateRequest {
        expected_base: revision.clone(),
        ..Default::default()
    };
    let tiles = paint_tiles(&next, &bounds, &request.cancellation, &mut stats).unwrap();
    request.cancellation.cancel();
    assert!(matches!(
        renderer.commit(next, &request, PaintMode::Full, None, bounds, tiles, stats),
        Err(RenderError::Cancelled)
    ));
    assert_eq!(renderer.revision(), revision);
    assert_eq!(renderer.frame.as_ref().unwrap().pixels, pixels);
}

#[test]
fn rejected_allocation_and_readback_budgets_are_errors() {
    assert!(matches!(
        buffer(usize::MAX),
        Err(RenderError::BudgetExceeded)
    ));
    let mut renderer = RetainedRenderer::new(RetainedRenderConfig::default()).unwrap();
    let next = scene();
    let bounds = DevicePixelRect {
        x: 0,
        y: 0,
        width: 32,
        height: 32,
    };
    renderer.present(next, &UpdateRequest::default()).unwrap();
    renderer.config.max_update_bytes = 16;
    assert!(matches!(
        renderer.readback(bounds),
        Err(RenderError::BudgetExceeded)
    ));
    let error = RenderError::StaleRevision;
    assert!(std::error::Error::source(&error).is_none());
    assert!(error.to_string().contains("StaleRevision"));
    assert!(PreparedScene::new(
        &SceneOwner::new(),
        scene().scene,
        CanvasDescriptor {
            scale: f64::NAN,
            ..scene().canvas
        }
    )
    .is_err());
}

#[test]
fn metadata_shadows_are_owned_and_hint_count_is_bounded() {
    let mut scene = scene();
    // The full styled bridge is the authority for all shadow layers.
    let native = PreparedPaintScene::from_html("<body style='margin:0'><div style='width:10px;height:10px;box-shadow:2px 3px 4px red, 4px 5px 6px blue'></div></body>","",crate::Viewport { width:32,height:32 },&crate::ImageAssets::new(),&crate::ScreenshotOptions::default()).unwrap();
    assert!(!native
        .layout()
        .paint_metadata()
        .unwrap()
        .shadow_layers()
        .is_empty());
    scene = PreparedScene::new(&scene.owner, Rc::new(native), scene.canvas).unwrap();
    assert!(!scene.layers.is_empty());
    let mut renderer = RetainedRenderer::new(RetainedRenderConfig::default()).unwrap();
    let owner = scene.owner.clone();
    let source = scene.scene.clone();
    let canvas = scene.canvas;
    renderer.present(scene, &UpdateRequest::default()).unwrap();
    renderer.config.max_scene_items = 1;
    let hint = source.source_at_path(&[0]).unwrap();
    let request = UpdateRequest {
        expected_base: renderer.revision(),
        changed_roots: vec![hint.clone(), hint],
        ..Default::default()
    };
    assert!(matches!(
        renderer.present(
            PreparedScene::new(&owner, source, canvas).unwrap(),
            &request
        ),
        Err(RenderError::BudgetExceeded)
    ));
}

#[test]
fn polygon_sidecar_changes_invalidate_equal_bounds() {
    let viewport = crate::Viewport {
        width: 32,
        height: 32,
    };
    let html = |path: &str| {
        format!("<body style='margin:0'><div style='width:30px;height:30px;background:red;clip-path:polygon({path})'></div></body>")
    };
    let capture = |path: &str| {
        PreparedPaintScene::from_html(
            &html(path),
            "",
            viewport,
            &crate::ImageAssets::new(),
            &crate::ScreenshotOptions::default(),
        )
        .unwrap()
    };
    let owner = SceneOwner::new();
    let canvas = CanvasDescriptor {
        width: 32,
        height: 32,
        scale: 1.0,
        background: Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
    };
    let old = PreparedScene::new(&owner, Rc::new(capture("0 0, 100% 0, 0 100%")), canvas).unwrap();
    let next = PreparedScene::new(
        &owner,
        Rc::new(capture("100% 100%, 100% 0, 0 100%")),
        canvas,
    )
    .unwrap();
    let config = RetainedRenderConfig::default();
    let old_items = crate::retained_damage::items(&old, config).unwrap();
    let next_items = crate::retained_damage::items(&next, config).unwrap();
    let mut stats = RenderWorkStats::default();
    assert!(matches!(
        crate::retained_damage::compare(&old, &old_items, &next, &next_items, &mut stats).unwrap(),
        crate::retained_damage::Damage::Full(FullRepaintReason::ResourcesChanged)
    ));
}
