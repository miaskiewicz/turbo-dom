//! `cargo run -p turbo-dom-raster --example composed_component`
//! The embedder supplies the already resolved composed forest. In particular,
//! assigned light children replace slots before this boundary. Closed-root
//! access belongs to the trusted capture, never to this painting API.
use turbo_dom_layout::layout_snapshot::{SnapshotInputs, SourceId, SourceIdentity};
use turbo_dom_layout::{
    ComputedStyle, FontRegistry, ImageCtx, NoImages, StyledElement, StyledNode, Tag,
};
use turbo_dom_raster::{PaintImages, PreparedPaintScene, Viewport};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let fonts = FontRegistry::new();
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 100.0,
        height: 60.0,
        fonts: &fonts,
        images: &images,
    };
    let assigned_child = StyledNode::Element(StyledElement {
        tag: Tag::Html("span".into()),
        attrs: vec![],
        source: None,
        style: ComputedStyle::from_pairs([
            ("display", "block"),
            ("width", "20px"),
            ("height", "10px"),
            ("background-color", "red"),
        ]),
        children: vec![],
    });
    let forest = [StyledNode::Element(StyledElement {
        tag: Tag::Html("example-host".into()),
        attrs: vec![],
        source: None,
        style: ComputedStyle::from_pairs([
            ("display", "block"),
            ("width", "30px"),
            ("height", "20px"),
        ]),
        children: vec![assigned_child],
    })];
    let sources = [
        SourceIdentity {
            id: SourceId(1),
            path: vec![0],
        },
        SourceIdentity {
            id: SourceId(2),
            path: vec![0, 0],
        },
    ];
    // Identical public paint boundary for a captured open host and for a closed
    // root whose reference the native embedder retained at creation.
    for capture_kind in ["open host capture", "trusted closed host capture"] {
        let scene = PreparedPaintScene::from_composed_styled(
            &forest,
            &sources,
            &[SourceId(1)],
            &inputs,
            PaintImages::new(),
        )?;
        let selected = scene.select(&scene.composed_host(SourceId(1))?)?;
        let image = scene.component_rgba_with_work(
            &selected,
            Viewport {
                width: 100,
                height: 60,
            },
            1.0,
        )?;
        assert_eq!(&image.output.rgba()[0..4], &[255, 0, 0, 255]);
        assert_eq!(image.work.full_context_capture_calls, 0);
        println!("{capture_kind}: {:?}", image.work);
    }
    Ok(())
}
