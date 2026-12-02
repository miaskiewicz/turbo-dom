use std::fmt::Write;
use std::rc::Rc;
use turbo_dom_raster::{
    CanvasDescriptor, DecodedScreenshot, DevicePixelRect, FallbackPolicy, FrameDelta,
    FullRepaintReason, ImageAssets, PaintMode, PreparedPaintScene, PreparedScene, RenderError,
    RetainedRenderConfig, RetainedRenderer, SceneOwner, ScreenshotOptions, UpdateOutcome,
    UpdateRequest, Viewport,
};

fn canvas() -> CanvasDescriptor {
    CanvasDescriptor {
        width: 256,
        height: 256,
        scale: 1.0,
        background: turbo_dom_layout::Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
    }
}
fn capture(html: &str, canvas: CanvasDescriptor) -> Rc<PreparedPaintScene> {
    Rc::new(
        PreparedPaintScene::from_html(
            html,
            "",
            Viewport {
                width: canvas.width,
                height: canvas.height,
            },
            &ImageAssets::new(),
            &ScreenshotOptions::default(),
        )
        .unwrap(),
    )
}
fn prep(
    owner: &SceneOwner,
    scene: &Rc<PreparedPaintScene>,
    canvas: CanvasDescriptor,
) -> PreparedScene {
    PreparedScene::new(owner, scene.clone(), canvas).unwrap()
}
fn full(scene: &PreparedPaintScene, canvas: CanvasDescriptor) -> DecodedScreenshot {
    scene
        .screenshot(canvas.width, canvas.height, canvas.background, canvas.scale)
        .unwrap()
        .rgba()
        .unwrap()
}
fn renderer() -> RetainedRenderer {
    RetainedRenderer::new(RetainedRenderConfig {
        tile_size: 32,
        ..Default::default()
    })
    .unwrap()
}
fn apply(
    renderer: &mut RetainedRenderer,
    owner: &SceneOwner,
    scene: &Rc<PreparedPaintScene>,
    canvas: CanvasDescriptor,
) -> FrameDelta {
    let request = UpdateRequest {
        expected_base: renderer.revision(),
        ..Default::default()
    };
    match renderer
        .present(prep(owner, scene, canvas), &request)
        .unwrap()
    {
        UpdateOutcome::Applied(delta) => *delta,
        UpdateOutcome::NeedsFullRepaint(_) => panic!("unexpected refusal"),
    }
}
fn read(renderer: &RetainedRenderer, canvas: CanvasDescriptor) -> DecodedScreenshot {
    let (width, height) = canvas.pixel_size().unwrap();
    renderer
        .readback(DevicePixelRect {
            x: 0,
            y: 0,
            width,
            height,
        })
        .unwrap()
}
fn patch(previous: Option<DecodedScreenshot>, delta: &FrameDelta) -> DecodedScreenshot {
    let (width, height) = delta.canvas.pixel_size().unwrap();
    let mut rgba = if delta.mode == PaintMode::Full {
        vec![0; width as usize * height as usize * 4]
    } else {
        previous.unwrap().rgba().to_vec()
    };
    for (index, tile) in delta.tiles.iter().enumerate() {
        assert_eq!(tile.bounds, delta.dirty_rects[index]);
        assert_eq!(tile.stride(), tile.image.width() as usize * 4);
        for other in &delta.tiles[..index] {
            let (a, b) = (tile.bounds, other.bounds);
            assert!(
                a.x + a.width <= b.x
                    || b.x + b.width <= a.x
                    || a.y + a.height <= b.y
                    || b.y + b.height <= a.y
            );
        }
        for y in 0..tile.bounds.height as usize {
            let start =
                ((y + tile.bounds.y as usize) * width as usize + tile.bounds.x as usize) * 4;
            rgba[start..start + tile.stride()]
                .copy_from_slice(&tile.image.rgba()[y * tile.stride()..(y + 1) * tile.stride()]);
        }
    }
    DecodedScreenshot::new(width, height, rgba).unwrap()
}
fn html(color: &str, left: i32) -> String {
    format!("<html><body style='margin:0;background:white'><div style='position:absolute;left:{left}px;top:20px;width:18px;height:18px;background:{color}'></div><div style='position:absolute;left:45px;top:25px;width:35px;height:35px;background:#00ff0080'></div></body></html>")
}

#[test]
fn local_changes_clear_old_pixels_replay_overlap_and_ignore_incomplete_hints() {
    let owner = SceneOwner::new();
    let mut renderer = renderer();
    let mut previous = None;
    for (i, (color, left)) in [
        ("red", 20),
        ("blue", 20),
        ("transparent", 45),
        ("#ff000080", 60),
        ("green", -5),
        ("green", -5),
    ]
    .into_iter()
    .enumerate()
    {
        let scene = capture(&html(color, left), canvas());
        let delta = apply(&mut renderer, &owner, &scene, canvas());
        assert_eq!(delta.stats.capture_calls, 0);
        assert_eq!(delta.stats.layout_calls, 0);
        if i == 0 {
            assert_eq!(delta.mode, PaintMode::Full);
        } else if i == 5 {
            assert_eq!(delta.mode, PaintMode::NoChange);
            assert!(delta.tiles.is_empty());
            assert_eq!(delta.stats.paint.paint_calls, 0);
        } else {
            assert_eq!(delta.mode, PaintMode::Incremental);
            assert!(delta.stats.output_bytes < 256 * 256 * 4);
            assert!(delta.stats.reused_tiles > 0);
        }
        let result = patch(previous, &delta);
        assert_eq!(result, full(&scene, canvas()), "phase {i}");
        assert_eq!(read(&renderer, canvas()), result);
        previous = Some(result);
    }
}

#[test]
fn same_scene_reuse_and_source_hints_are_validated_before_noop() {
    let owner = SceneOwner::new();
    let scene = capture(&html("red", 20), canvas());
    let foreign = capture(&html("red", 20), canvas());
    let mut renderer = renderer();
    apply(&mut renderer, &owner, &scene, canvas());
    let revision = renderer.revision();
    let request = UpdateRequest {
        expected_base: revision.clone(),
        changed_roots: vec![foreign.source_at_path(&[0]).unwrap()],
        ..Default::default()
    };
    assert!(matches!(
        renderer.present(prep(&owner, &scene, canvas()), &request),
        Err(RenderError::ForeignSource)
    ));
    assert_eq!(renderer.revision(), revision);
    let request = UpdateRequest {
        expected_base: revision,
        changed_roots: vec![scene.source_at_path(&[0]).unwrap()],
        ..Default::default()
    };
    match renderer
        .present(prep(&owner, &scene, canvas()), &request)
        .unwrap()
    {
        UpdateOutcome::Applied(delta) => {
            assert_eq!(delta.mode, PaintMode::NoChange);
            assert!(delta.tiles.is_empty());
        }
        UpdateOutcome::NeedsFullRepaint(_) => panic!("unexpected refusal"),
    }
}

#[test]
fn stale_foreign_cancelled_and_budgeted_updates_leave_frame_usable() {
    let owner = SceneOwner::new();
    let first = capture(&html("red", 20), canvas());
    let next = capture(&html("blue", 20), canvas());
    let mut renderer = renderer();
    let delta = apply(&mut renderer, &owner, &first, canvas());
    apply(&mut renderer, &owner, &next, canvas());
    let revision = renderer.revision();
    let pixels = read(&renderer, canvas());
    let request = UpdateRequest {
        expected_base: Some(delta.to),
        ..Default::default()
    };
    assert!(matches!(
        renderer.present(prep(&owner, &first, canvas()), &request),
        Err(RenderError::StaleRevision)
    ));
    let request = UpdateRequest {
        expected_base: revision.clone(),
        ..Default::default()
    };
    assert!(matches!(
        renderer.present(prep(&SceneOwner::new(), &first, canvas()), &request),
        Err(RenderError::ForeignOwner)
    ));
    let request = UpdateRequest {
        expected_base: revision.clone(),
        ..Default::default()
    };
    request.cancellation.cancel();
    assert!(matches!(
        renderer.present(prep(&owner, &first, canvas()), &request),
        Err(RenderError::Cancelled)
    ));
    let huge = CanvasDescriptor {
        width: 8192,
        height: 8192,
        ..canvas()
    };
    let request = UpdateRequest {
        expected_base: revision.clone(),
        ..Default::default()
    };
    assert!(matches!(
        renderer.present(prep(&owner, &first, huge), &request),
        Err(RenderError::BudgetExceeded)
    ));
    assert_eq!(renderer.revision(), revision);
    assert_eq!(read(&renderer, canvas()), pixels);
    renderer.reset();
    assert!(matches!(
        renderer.readback(DevicePixelRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1
        }),
        Err(RenderError::NoFrame)
    ));
    let request = UpdateRequest {
        expected_base: revision,
        ..Default::default()
    };
    assert!(matches!(
        renderer.present(prep(&owner, &first, canvas()), &request),
        Err(RenderError::StaleRevision)
    ));
    apply(&mut renderer, &owner, &first, canvas());
}

#[test]
fn fallback_policy_is_atomic_for_context_text_topology_and_canvas_changes() {
    let owner = SceneOwner::new();
    let first = capture(&html("red", 20), canvas());
    let mut renderer = renderer();
    let initial = UpdateRequest {
        fallback: FallbackPolicy::ReturnNeedsFullRepaint,
        ..Default::default()
    };
    assert!(matches!(
        renderer
            .present(prep(&owner, &first, canvas()), &initial)
            .unwrap(),
        UpdateOutcome::NeedsFullRepaint(FullRepaintReason::FirstPresentation)
    ));
    assert!(renderer.revision().is_none());
    apply(&mut renderer, &owner, &first, canvas());
    let cases = [
        (
            html("blue", 20).replace("<body ", "<body style='opacity:0.5' "),
            canvas(),
        ),
        (
            "<html><body style='margin:0'>New text</body></html>".into(),
            canvas(),
        ),
        (
            "<html><body style='margin:0'><div></div></body></html>".into(),
            canvas(),
        ),
        (
            html("red", 20),
            CanvasDescriptor {
                width: 257,
                ..canvas()
            },
        ),
    ];
    for (html, canvas) in cases {
        let scene = capture(&html, canvas);
        let revision = renderer.revision();
        let pixels = read(&renderer, super_canvas());
        let request = UpdateRequest {
            expected_base: revision.clone(),
            fallback: FallbackPolicy::ReturnNeedsFullRepaint,
            ..Default::default()
        };
        assert!(matches!(
            renderer
                .present(prep(&owner, &scene, canvas), &request)
                .unwrap(),
            UpdateOutcome::NeedsFullRepaint(_)
        ));
        assert_eq!(renderer.revision(), revision);
        assert_eq!(read(&renderer, super_canvas()), pixels);
    }
}
fn super_canvas() -> CanvasDescriptor {
    canvas()
}

#[test]
fn complex_mutation_sequences_match_fresh_native_full_renders() {
    let cases = [
        ("<div style='width:20px;height:20px;background:red'></div>","<div style='width:35px;height:40px;background:blue'></div>"),
        ("<div style='transform:rotate(15deg);background:red;width:30px;height:30px'></div>","<div style='transform:rotate(25deg);background:blue;width:30px;height:30px'></div>"),
        ("<div style='opacity:.5;width:50px;height:50px;background:red'><p>A</p></div>","<div style='opacity:.8;width:50px;height:50px;background:blue'><p>B</p></div>"),
        ("<div style='overflow:hidden;width:20px;height:20px'><div style='background:red;width:40px;height:40px'></div></div>","<div style='overflow:hidden;width:25px;height:25px'><div style='background:blue;width:40px;height:40px'></div></div>"),
        ("<div style='background:red;box-shadow:4px 5px 3px blue;width:20px;height:20px'></div>","<div style='background:blue;box-shadow:2px 3px 4px red;width:20px;height:20px'></div>"),
        ("<div style='display:flex'><div style='width:20px;height:20px;background:red'></div><div style='width:20px;height:20px;background:blue'></div></div>","<div style='display:flex'><div style='width:80px;height:20px;background:red'></div><div style='width:20px;height:20px;background:green'></div></div>"),
        ("<p style='font-size:10px'>Hello</p>","<p style='font-size:18px'>World</p>"),
        ("<div style='width:20px;height:20px;background:red'></div><div>kept</div>","<div>kept</div>"),
        ("<div style='filter:blur(2px);background:red;width:20px;height:20px'></div>","<div style='filter:blur(2px);background:blue;width:20px;height:20px'></div>"),
    ];
    for (before, after) in cases {
        let owner = SceneOwner::new();
        let mut renderer = renderer();
        let wrap = |html| format!("<html><body style='margin:0'>{html}</body></html>");
        let a = capture(&wrap(before), canvas());
        let b = capture(&wrap(after), canvas());
        let first = apply(&mut renderer, &owner, &a, canvas());
        let second = apply(&mut renderer, &owner, &b, canvas());
        let patched = patch(Some(patch(None, &first)), &second);
        assert_eq!(patched, full(&b, canvas()), "{after}");
        assert_eq!(read(&renderer, canvas()), patched);
    }
}

#[test]
fn fractional_dpr_background_replace_and_readback_validation() {
    let owner = SceneOwner::new();
    let mut renderer = renderer();
    let c = CanvasDescriptor {
        scale: 1.5,
        ..canvas()
    };
    let scene = capture(&html("#ff000080", 20), c);
    let a = apply(&mut renderer, &owner, &scene, c);
    assert_eq!(patch(None, &a), full(&scene, c));
    let next = capture(&html("#0000ff80", 23), c);
    let b = apply(&mut renderer, &owner, &next, c);
    assert_eq!(patch(Some(full(&scene, c)), &b), full(&next, c));
    for bounds in [
        DevicePixelRect {
            x: u32::MAX,
            y: 0,
            width: 1,
            height: 1,
        },
        DevicePixelRect {
            x: 0,
            y: 0,
            width: 0,
            height: 1,
        },
    ] {
        assert!(matches!(
            renderer.readback(bounds),
            Err(RenderError::InvalidRegion)
        ));
    }
    let c = CanvasDescriptor {
        background: turbo_dom_layout::Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
        ..c
    };
    let delta = apply(&mut renderer, &owner, &next, c);
    assert_eq!(delta.mode, PaintMode::Full);
    assert_eq!(patch(None, &delta), full(&next, c));
}

#[test]
fn large_page_two_edits_reduce_paint_dispatch_and_output_without_full_readback() {
    let c = CanvasDescriptor {
        width: 512,
        height: 4096,
        ..canvas()
    };
    let make = |changed| {
        let mut html = "<html><body style='margin:0'>".to_string();
        for index in 0..200 {
            write!(
                html,
                "<div style='height:20px;width:20px;background:{}'></div>",
                if changed && [10, 150].contains(&index) {
                    "blue"
                } else {
                    "red"
                }
            )
            .unwrap();
        }
        html + "</body></html>"
    };
    let owner = SceneOwner::new();
    let mut renderer = renderer();
    let a = capture(&make(false), c);
    let b = capture(&make(true), c);
    let initial = apply(&mut renderer, &owner, &a, c);
    let delta = apply(&mut renderer, &owner, &b, c);
    let work = b
        .screenshot(c.width, c.height, c.background, c.scale)
        .unwrap()
        .rgba_with_work()
        .unwrap();
    assert_eq!(delta.mode, PaintMode::Incremental);
    assert!(delta.stats.output_bytes < initial.stats.output_bytes / 10);
    assert!(delta.stats.paint.own_paint_visits < work.work.own_paint_visits / 4);
    assert_eq!(patch(Some(patch(None, &initial)), &delta), work.output);
}

#[test]
fn decoded_image_change_and_eviction_use_atomic_full_fallback() {
    let c = canvas();
    let html = "<body style='margin:0'><img src='a.png' width='20' height='20'><div style='width:20px;height:20px;background:red'></div></body>";
    let make = |color: Option<tiny_skia::Color>| {
        let mut images = ImageAssets::new();
        if let Some(color) = color {
            let mut image = tiny_skia::Pixmap::new(1, 1).unwrap();
            image.fill(color);
            images.insert("a.png".into(), image.encode_png().unwrap());
        }
        Rc::new(
            PreparedPaintScene::from_html(
                html,
                "",
                Viewport {
                    width: c.width,
                    height: c.height,
                },
                &images,
                &ScreenshotOptions::default(),
            )
            .unwrap(),
        )
    };
    let owner = SceneOwner::new();
    let mut renderer = renderer();
    let red = make(Some(tiny_skia::Color::from_rgba8(255, 0, 0, 255)));
    apply(&mut renderer, &owner, &red, c);
    for next in [
        make(Some(tiny_skia::Color::from_rgba8(0, 0, 255, 255))),
        make(None),
    ] {
        let revision = renderer.revision();
        let before = read(&renderer, c);
        let request = UpdateRequest {
            expected_base: revision.clone(),
            fallback: FallbackPolicy::ReturnNeedsFullRepaint,
            ..Default::default()
        };
        assert!(matches!(
            renderer.present(prep(&owner, &next, c), &request).unwrap(),
            UpdateOutcome::NeedsFullRepaint(FullRepaintReason::ResourcesChanged)
        ));
        assert_eq!(renderer.revision(), revision);
        assert_eq!(read(&renderer, c), before);
        let delta = apply(&mut renderer, &owner, &next, c);
        assert_eq!(delta.mode, PaintMode::Full);
        assert_eq!(patch(None, &delta), full(&next, c));
    }
}

#[test]
fn independent_equal_text_images_and_patterns_are_exact_noops() {
    for html in [
        "<p style='font:12px serif'>Equal shaped text</p>",
        "<img src=missing width=10 height=10>",
        "<div style='height:20px;width:20px;background:linear-gradient(red,blue);background-size:2px 2px'></div>",
        "<div style='height:20px;width:20px;opacity:.5;transform:rotate(5deg);background:red'></div>",
    ] {
        let owner = SceneOwner::new();
        let mut renderer = renderer();
        let a = capture(html,canvas());
        let b = capture(html,canvas());
        apply(&mut renderer,&owner,&a,canvas());
        let delta = apply(&mut renderer,&owner,&b,canvas());
        assert_eq!(delta.mode,PaintMode::NoChange,"{html}");
        assert_eq!(delta.stats.output_bytes,0);
        assert_eq!(read(&renderer,canvas()),full(&b,canvas()));
    }
}

#[test]
fn inherited_sibling_has_and_grid_changes_are_compared_beyond_the_hint() {
    for (before,after,css) in [
        ("<div class=a><i></i><b></b></div>","<div class=b><i></i><b></b></div>","i,b{display:block;width:15px;height:15px;background:var(--ink)}.a{--ink:red}.b{--ink:blue}"),
        ("<i></i><b></b>","<i class=on></i><b></b>","b{display:block;width:20px;height:20px;background:red}i.on+b{background:blue}"),
        ("<div><i></i></div>","<div><i class=on></i></div>","div{width:20px;height:20px;background:red}div:has(.on){background:blue}"),
        ("<div class=a><i></i><b></b></div>","<div class=b><i></i><b></b></div>","div{display:grid;grid-template-columns:20px 20px}.b{grid-template-columns:60px 20px}i,b{height:20px;background:red}b{background:blue}"),
    ] {
        let owner = SceneOwner::new();
        let mut renderer = renderer();
        let html = |body| format!("<style>body{{margin:0}}{css}</style>{body}");
        let a = capture(&html(before),canvas());
        let b = capture(&html(after),canvas());
        let initial = apply(&mut renderer,&owner,&a,canvas());
        let request = UpdateRequest { expected_base:renderer.revision(),changed_roots:vec![b.source_at_path(&[0]).unwrap()],..Default::default() };
        let UpdateOutcome::Applied(delta) = renderer.present(prep(&owner,&b,canvas()),&request).unwrap() else { panic!("unexpected fallback refusal"); };
        assert_eq!(patch(Some(patch(None,&initial)),&delta),full(&b,canvas()));
    }
}

#[test]
fn budgets_reject_outputs_resources_and_oversized_scenes_without_losing_old_frame() {
    let small = CanvasDescriptor {
        width: 16,
        height: 16,
        ..canvas()
    };
    let owner = SceneOwner::new();
    let first = capture("<body style='margin:0;background:red'></body>", small);
    for config in [
        RetainedRenderConfig {
            max_update_bytes: 1024,
            ..Default::default()
        },
        RetainedRenderConfig {
            max_tiles: 1,
            tile_size: 16,
            ..Default::default()
        },
        RetainedRenderConfig {
            max_resource_bytes: 4096,
            ..Default::default()
        },
        RetainedRenderConfig {
            max_scene_items: 3,
            ..Default::default()
        },
    ] {
        let mut renderer = RetainedRenderer::new(config).unwrap();
        apply(&mut renderer, &owner, &first, small);
        let revision = renderer.revision();
        let next = capture("<body><p>Text</p><p>more</p><p>again</p></body>", canvas());
        let request = UpdateRequest {
            expected_base: revision.clone(),
            ..Default::default()
        };
        assert!(matches!(
            renderer.present(prep(&owner, &next, canvas()), &request),
            Err(RenderError::BudgetExceeded)
        ));
        assert_eq!(renderer.revision(), revision);
        assert_eq!(read(&renderer, small), full(&first, small));
    }
    for config in [
        RetainedRenderConfig {
            tile_size: 0,
            ..Default::default()
        },
        RetainedRenderConfig {
            tile_size: 4097,
            ..Default::default()
        },
        RetainedRenderConfig {
            max_scene_items: 0,
            ..Default::default()
        },
        RetainedRenderConfig {
            max_tiles: 0,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            RetainedRenderer::new(config),
            Err(RenderError::InvalidConfig)
        ));
    }
}

#[test]
fn retained_full_frames_match_recorded_chrome_region_controls() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/region_chrome158.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let png: Vec<u8> = case["full_png"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| u8::try_from(n.as_u64().unwrap()).unwrap())
            .collect();
        let expected = image::load_from_memory(&png).unwrap().to_rgba8();
        let scale = case["scale"].as_f64().unwrap();
        let c = CanvasDescriptor {
            width: 16,
            height: 16,
            scale,
            ..canvas()
        };
        let scene = capture(case["html"].as_str().unwrap(), c);
        let owner = SceneOwner::new();
        let mut renderer = renderer();
        let delta = apply(&mut renderer, &owner, &scene, c);
        assert_eq!(patch(None, &delta).rgba(), expected.as_raw());
    }
}

#[test]
fn canvas_wide_damage_is_a_typed_full_fallback() {
    let c = canvas();
    let owner = SceneOwner::new();
    let mut renderer = renderer();
    let before = capture(
        "<body style='margin:0;height:256px;background:red'></body>",
        c,
    );
    let after = capture(
        "<body style='margin:0;height:256px;background:blue'></body>",
        c,
    );
    apply(&mut renderer, &owner, &before, c);
    let revision = renderer.revision();
    let request = UpdateRequest {
        expected_base: revision.clone(),
        fallback: FallbackPolicy::ReturnNeedsFullRepaint,
        ..Default::default()
    };
    assert!(matches!(
        renderer.present(prep(&owner, &after, c), &request).unwrap(),
        UpdateOutcome::NeedsFullRepaint(FullRepaintReason::LargeDamage)
    ));
    assert_eq!(renderer.revision(), revision);
    let delta = apply(&mut renderer, &owner, &after, c);
    assert_eq!(delta.fallback_reason, Some(FullRepaintReason::LargeDamage));
    assert_eq!(patch(None, &delta), full(&after, c));
}

#[test]
fn deterministic_200_step_paint_corpus_reconstructs_every_pixel() {
    let c = CanvasDescriptor {
        width: 128,
        height: 128,
        scale: 1.25,
        ..canvas()
    };
    let owner = SceneOwner::new();
    let mut renderer = renderer();
    let mut state = 0x585u32;
    let mut previous = None;
    for phase in 0..200 {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let x = i32::try_from(state % 180).unwrap() - 40;
        let y = i32::try_from((state >> 8) % 160).unwrap() - 20;
        let width = state % 50 + 1;
        let ink = [
            "#ff000080",
            "transparent",
            "linear-gradient(red,blue)",
            "green",
        ][phase % 4];
        let html = format!("<body style='margin:0'><div style='position:absolute;left:{x}px;top:{y}px;width:{width}px;height:25px;border:2px solid black;border-radius:4px;background:{ink}'></div><div style='position:absolute;left:45px;top:15px;width:50px;height:60px;background:#0000ff80'></div></body>");
        let scene = capture(&html, c);
        let delta = apply(&mut renderer, &owner, &scene, c);
        let next = patch(previous, &delta);
        assert_eq!(next, full(&scene, c), "phase {phase}");
        previous = Some(next);
    }
}

#[test]
fn trusted_composed_capture_updates_match_full_paint_without_detaching_subtrees() {
    use turbo_dom_layout::layout_snapshot::{SnapshotInputs, SourceId, SourceIdentity};
    use turbo_dom_layout::{
        ComputedStyle, FontRegistry, ImageCtx, NoImages, StyledElement, StyledNode, Tag,
    };
    let c = canvas();
    let owner = SceneOwner::new();
    let mut renderer = renderer();
    let mut previous = None;
    for color in ["red", "blue", "transparent"] {
        let child = StyledNode::Element(StyledElement {
            tag: Tag::Html("slot".into()),
            attrs: vec![],
            style: ComputedStyle::from_pairs([
                ("display", "block"),
                ("width", "20px"),
                ("height", "20px"),
                ("background-color", color),
            ]),
            children: vec![],
            source: None,
        });
        let host = StyledNode::Element(StyledElement {
            tag: Tag::Html("div".into()),
            attrs: vec![],
            style: ComputedStyle::from_pairs([
                ("display", "block"),
                ("width", "40px"),
                ("height", "40px"),
            ]),
            children: vec![child],
            source: None,
        });
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = SnapshotInputs {
            width: 256.,
            height: 256.,
            fonts: &fonts,
            images: &images,
        };
        let ids = [
            SourceIdentity {
                id: SourceId(1),
                path: vec![0],
            },
            SourceIdentity {
                id: SourceId(2),
                path: vec![0, 0],
            },
        ];
        let scene = Rc::new(
            PreparedPaintScene::from_composed_styled(
                &[host],
                &ids,
                &[SourceId(1)],
                &inputs,
                turbo_dom_raster::PaintImages::new(),
            )
            .unwrap(),
        );
        let delta = apply(&mut renderer, &owner, &scene, c);
        let next = patch(previous, &delta);
        assert_eq!(next, full(&scene, c));
        previous = Some(next);
    }
}

#[test]
fn raw_geometry_without_private_paint_evidence_cannot_authorize_local_repaint() {
    use turbo_dom_layout::layout_snapshot::{
        snapshot_styled_tree, SnapshotInputs, SourceId, SourceIdentity,
    };
    use turbo_dom_layout::{
        ComputedStyle, Diagnostics, FontRegistry, ImageCtx, NoImages, StyledElement, StyledNode,
        Tag,
    };
    let owner = SceneOwner::new();
    let mut renderer = renderer();
    let make = |color| {
        let node = StyledNode::Element(StyledElement {
            tag: Tag::Html("div".into()),
            attrs: vec![],
            style: ComputedStyle::from_pairs([
                ("display", "block"),
                ("width", "20px"),
                ("height", "20px"),
                ("background-color", color),
            ]),
            children: vec![],
            source: None,
        });
        let fonts = FontRegistry::new();
        let images = ImageCtx {
            resolver: &NoImages,
            body_height: None,
        };
        let inputs = SnapshotInputs {
            width: 256.,
            height: 256.,
            fonts: &fonts,
            images: &images,
        };
        let snapshot = snapshot_styled_tree(
            &[node],
            &[SourceIdentity {
                id: SourceId(1),
                path: vec![0],
            }],
            &inputs,
            &mut Diagnostics::default(),
        )
        .unwrap();
        assert!(snapshot.paint_metadata().is_none());
        Rc::new(
            PreparedPaintScene::new(snapshot, turbo_dom_raster::PaintSceneResources::default())
                .unwrap(),
        )
    };
    let a = make("red");
    let b = make("blue");
    apply(&mut renderer, &owner, &a, canvas());
    let revision = renderer.revision();
    let request = UpdateRequest {
        expected_base: revision.clone(),
        fallback: FallbackPolicy::ReturnNeedsFullRepaint,
        ..Default::default()
    };
    assert!(matches!(
        renderer
            .present(prep(&owner, &b, canvas()), &request)
            .unwrap(),
        UpdateOutcome::NeedsFullRepaint(FullRepaintReason::UnknownEffects)
    ));
    assert_eq!(renderer.revision(), revision);
    assert_eq!(read(&renderer, canvas()), full(&a, canvas()));
}
