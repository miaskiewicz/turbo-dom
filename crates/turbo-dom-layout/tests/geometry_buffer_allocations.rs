//! Count only immutable geometry reads; capture and output provisioning are outside.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::HashMap;
use turbo_dom_layout::cssom_view::metrics::{
    element_geometry, element_geometry_into, GeometryReadError,
};
use turbo_dom_layout::layout_snapshot::{
    snapshot_html_live_tree_with_native_text, LayoutSnapshot, NativeTextOptions, Rect,
    SnapshotInputs, SourceId, SourceIdentity,
};
use turbo_dom_layout::test_support::literal::{self, Element, Node};
use turbo_dom_layout::{build_cascade, Diagnostics, ImageCtx, NoImages};

struct CountingAllocator;
thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}
fn record() {
    if COUNTING.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
    }
}
// SAFETY: all original arguments are delegated unchanged to System.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record();
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record();
        unsafe { System.realloc(pointer, layout, size) }
    }
}
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn counted<T>(f: impl FnOnce() -> T) -> (T, usize) {
    ALLOCATIONS.with(|count| count.set(0));
    COUNTING.with(|enabled| enabled.set(true));
    let result = f();
    COUNTING.with(|enabled| enabled.set(false));
    (result, ALLOCATIONS.with(Cell::get))
}
fn record_name(element: &Element, id: SourceId, names: &mut HashMap<String, SourceId>) {
    for attr in &element.attrs {
        if attr.name == "id" {
            names.insert(attr.value.clone(), id);
        }
    }
}
fn identities(
    nodes: &[Node],
    path: &mut Vec<usize>,
    output: &mut Vec<SourceIdentity>,
    names: &mut HashMap<String, SourceId>,
) {
    for (index, node) in nodes.iter().enumerate() {
        path.push(index);
        let id = SourceId(output.len() as u64 + 1);
        output.push(SourceIdentity {
            id,
            path: path.clone(),
        });
        if let Node::Element(element) = node {
            record_name(element, id, names);
            identities(&element.children, path, output, names);
        }
        path.pop();
    }
}
fn fixture() -> (LayoutSnapshot, HashMap<String, SourceId>) {
    let nodes = literal::parse_html("<div id=box style='display:block;width:40px;height:20px;border:2px solid;padding:3px'></div><div style='display:block;width:100px;font-family:Fira Code;font-size:16px;line-height:24px'><span id=inline>abc<br>def<br>ghi</span></div><div id=hidden style='display:none'></div><span id=unsupported style='vertical-align:middle'>middle</span>").unwrap();
    let mut ids = Vec::new();
    let mut names = HashMap::new();
    identities(&nodes, &mut Vec::new(), &mut ids, &mut names);
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let fonts = turbo_dom_layout::test_support::fixture_fonts();
    let snapshot = snapshot_html_live_tree_with_native_text(
        &literal::tree(&nodes).input(),
        &ids,
        &build_cascade("", "", turbo_dom_layout::style::TokenSet::default()),
        &NativeTextOptions {
            original_text: &[],
            svg_viewports: &[],
            layout_scale: 1.0,
        },
        &SnapshotInputs {
            width: 400.0,
            height: 300.0,
            fonts: &fonts,
            images: &images,
        },
        &mut Diagnostics::default(),
    )
    .unwrap();
    (snapshot, names)
}
const SENTINEL: Rect = Rect {
    x: -1.0,
    y: -2.0,
    width: -3.0,
    height: -4.0,
};

#[test]
fn first_and_repeated_queries_and_typed_errors_allocate_nothing() {
    let (snapshot, names) = fixture();
    let mut output = [SENTINEL; 32];
    // No earlier call to either geometry API can warm this first read.
    let (first, count) = counted(|| element_geometry_into(&snapshot, names["inline"], &mut output));
    assert_eq!(count, 0);
    let first = first.unwrap();
    assert!(first.rect_count >= 3);
    let expected = element_geometry(&snapshot, names["inline"]).unwrap();
    assert_eq!(&output[..first.rect_count], expected.rects);
    for key in ["box", "inline", "hidden"] {
        let (actual, count) = counted(|| element_geometry_into(&snapshot, names[key], &mut output));
        assert_eq!(count, 0, "{key}");
        let actual = actual.unwrap();
        let old = element_geometry(&snapshot, names[key]).unwrap();
        assert_eq!(actual.bounds, old.bounds);
        assert_eq!(actual.client, old.client);
        assert_eq!(actual.offset, old.offset);
        assert_eq!(&output[..actual.rect_count], old.rects);
    }
    let text = snapshot
        .sources()
        .iter()
        .find(|source| source.kind == turbo_dom_layout::layout_snapshot::SourceKind::Text)
        .unwrap()
        .id;
    for (id, expected) in [
        (SourceId(u64::MAX), GeometryReadError::MissingSource),
        (text, GeometryReadError::NotElement),
    ] {
        let mut buffer = [SENTINEL; 4];
        let (error, count) = counted(|| element_geometry_into(&snapshot, id, &mut buffer));
        assert_eq!(count, 0);
        assert_eq!(error, Err(expected));
        assert_eq!(buffer, [SENTINEL; 4]);
    }
    let (error, count) = counted(|| element_geometry_into(&snapshot, names["inline"], &mut []));
    assert_eq!(count, 0);
    assert_eq!(
        error,
        Err(GeometryReadError::BufferTooSmall {
            required: first.rect_count
        })
    );
    let (error, count) =
        counted(|| element_geometry_into(&snapshot, names["unsupported"], &mut output));
    assert_eq!(count, 0);
    assert!(matches!(
        error,
        Err(GeometryReadError::UnsupportedInline(_))
    ));
    for _ in 0..32 {
        let (actual, count) =
            counted(|| element_geometry_into(&snapshot, names["inline"], &mut output));
        assert_eq!(count, 0);
        assert_eq!(actual.unwrap(), first);
    }
}

#[test]
fn old_multifragment_query_is_a_positive_allocator_sensor_control() {
    let (snapshot, names) = fixture();
    let (legacy, count) = counted(|| element_geometry(&snapshot, names["inline"]));
    assert!(legacy.unwrap().rects.len() >= 3);
    assert!(count > 0, "old geometry must allocate real vectors");
    let (_, zeroed) = counted(|| std::hint::black_box(vec![0_u8; 1000]));
    assert!(zeroed > 0);
    let mut grow = Vec::with_capacity(1);
    grow.push(1_u8);
    let ((), grown) = counted(|| grow.extend_from_slice(&[2_u8; 100]));
    assert!(grown > 0);
}
