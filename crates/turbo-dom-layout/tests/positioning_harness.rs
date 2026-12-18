//! Offline harnesses for absolute-positioning containing-block resolution — the
//! behavior Wikipedia's taxobox timeline + cladogram rely on (absolute bars/labels
//! anchored to a `position:relative` ancestor, moved with it). Each lays a small
//! fixture through the real engine and asserts the absolute box lands on its
//! nearest positioned ancestor, not an outer one.

use turbo_dom_layout::FontRegistry;
use turbo_dom_layout::{layout_html, Diagnostics, Fragment, FragmentContent, Rgba};

fn lay(html: &str, w: f32) -> Fragment {
    let mut d = Diagnostics::default();
    layout_html(html, "", w, &FontRegistry::new(), &mut d).expect("layout")
}

fn rect(f: &Fragment, rgb: (u8, u8, u8)) -> Option<[f32; 4]> {
    // This fragment's own filled-box rect, if it paints exactly color `t`.
    fn own_rect(f: &Fragment, t: (u8, u8, u8)) -> Option<[f32; 4]> {
        let FragmentContent::Box {
            background: Some(Rgba { r, g, b, a }),
            ..
        } = &f.content
        else {
            return None;
        };
        (*a > 0 && (*r, *g, *b) == t).then_some([f.x, f.y, f.width, f.height])
    }
    fn go(f: &Fragment, t: (u8, u8, u8), o: &mut Option<[f32; 4]>) {
        // Pre-order, first match wins: once `o` is set it is never overwritten.
        if o.is_none() {
            *o = own_rect(f, t);
        }
        for c in &f.children {
            go(c, t, o);
        }
    }
    let mut o = None;
    go(f, rgb, &mut o);
    o
}

const RED: (u8, u8, u8) = (255, 0, 0);
const GREEN: (u8, u8, u8) = (0, 255, 0);

/// Assert an absolute child sits on its relative parent (`px`,`py`), not escaped.
fn assert_anchored(html: &str, parent: (u8, u8, u8)) {
    let f = lay(html, 1000.0);
    let p = rect(&f, parent).expect("relative parent");
    let c = rect(&f, RED).expect("absolute child");
    assert!(
        (c[0] - p[0]).abs() < 40.0 && (c[1] - p[1]).abs() < 40.0,
        "absolute child anchors to its relative ancestor (parent {p:?}, child {c:?})"
    );
}

#[test]
fn absolute_anchors_to_relative_block() {
    assert_anchored(
        r#"<body><div style="height:100px"></div>
            <div style="position:relative;margin-left:400px;width:200px;height:50px;background-color:#00ff00">
              <div style="position:absolute;left:0;top:0;width:40px;height:40px;background-color:#ff0000"></div>
            </div></body>"#,
        GREEN,
    );
}

#[test]
fn absolute_anchors_to_relative_inside_inline_block() {
    assert_anchored(
        r#"<body><span style="display:inline-block">
            <div style="position:relative;width:150px;height:40px;background-color:#00ff00">
              <div style="position:absolute;left:0;top:0;width:30px;height:30px;background-color:#ff0000"></div>
            </div></span></body>"#,
        GREEN,
    );
}

#[test]
fn absolute_anchors_to_relative_table_cell() {
    // The cell is laid at origin then translated to its grid slot — the absolute
    // child must move with it (Wikipedia's clade bars are `position:relative` tds).
    assert_anchored(
        r#"<body><table style="margin-left:400px"><tbody><tr>
            <td style="position:relative;width:200px;height:40px;background-color:#00ff00">
              <div style="position:absolute;left:10px;top:5px;width:20px;height:20px;background-color:#ff0000"></div>
            </td></tr></tbody></table></body>"#,
        GREEN,
    );
}

#[test]
fn absolute_anchors_to_relative_inside_float() {
    // Wikipedia's taxobox floats right; its timeline bars are absolute inside a
    // relative row within that float.
    assert_anchored(
        r#"<body><div style="float:right;width:250px;background-color:#cccccc">
            <div style="position:relative;width:200px;height:40px;background-color:#00ff00">
              <div style="position:absolute;left:0;top:0;width:30px;height:30px;background-color:#ff0000"></div>
            </div></div><p>body text body text body text</p></body>"#,
        GREEN,
    );
}

#[test]
fn nested_absolute_anchors_to_absolute_ancestor() {
    // A label absolutely positioned inside an absolutely positioned bar anchors to
    // the bar (the bar is itself a positioned containing block).
    let f = lay(
        r#"<body><div style="height:60px"></div>
            <div style="position:relative;margin-left:400px;width:250px;height:20px;background-color:#0000ff">
              <div style="position:absolute;left:50px;top:0;width:100px;height:20px;background-color:#00ff00">
                <div style="position:absolute;left:0;top:0;width:20px;height:20px;background-color:#ff0000"></div>
              </div>
            </div></body>"#,
        1000.0,
    );
    let bar = rect(&f, GREEN).expect("bar");
    let label = rect(&f, RED).expect("label");
    assert!(
        (label[0] - bar[0]).abs() < 2.0,
        "nested absolute label anchors to its absolute bar (bar x {}, label x {})",
        bar[0],
        label[0]
    );
}

#[test]
fn logical_sizes_and_insets_reach_static_layout() {
    let f = lay(
        r"<style>body{margin:0}.box{inline-size:52px;block-size:52px;background:red}.placed{position:absolute;inset-inline-start:90px;top:110px;inline-size:20px;block-size:20px;background:#00ff00}</style><div class=box></div><div class=placed></div>",
        400.0,
    );
    assert_eq!(rect(&f, RED), Some([0.0, 0.0, 52.0, 52.0]));
    assert_eq!(rect(&f, GREEN), Some([90.0, 110.0, 20.0, 20.0]));
}

#[test]
fn logical_size_controls_image_box() {
    let f = lay(
        r#"<style>body{margin:0}img{inline-size:52px;block-size:52px;background:red}</style><img src="missing.png" width="300" height="150">"#,
        400.0,
    );
    let bounds = rect(&f, RED).expect("image box");
    assert_eq!(&bounds[2..], &[52.0, 52.0]);
}

#[test]
fn logical_box_invalid_whitespace_preserves_cascade_semantics() {
    let html = "<style>body{margin:0}.parent{--v:1px\u{a0};width:100px}.child{width:40px;inline-size:var(--v);height:10px;background:red}.placed{position:absolute;left:40px;inset-inline-start:1px\u{a0};top:20px;width:10px;height:10px;background:#00ff00}</style><div class=parent><div class=child></div></div><div class=placed></div>";
    let f = lay(html, 400.0);
    assert_eq!(rect(&f, RED), Some([0.0, 0.0, 100.0, 10.0]));
    assert_eq!(rect(&f, GREEN), Some([40.0, 20.0, 10.0, 10.0]));
}

#[test]
fn logical_limits_vertical_and_rtl_match_chrome() {
    // Chrome for Testing 158: [[0,0,80,20],[60,20,40,70],[295,150,20,10]].
    let html = "<style>body{margin:0}#a{inline-size:100px;min-inline-size:60px;max-inline-size:80px;block-size:10px;min-block-size:20px;max-block-size:30px;background:red}#p{writing-mode:vertical-rl;width:100px;height:100px}#b{inline-size:60px;min-inline-size:70px;max-inline-size:80px;block-size:30px;min-block-size:40px;max-block-size:50px;background:#00ff00}#q{position:absolute;left:200px;top:150px;width:120px;height:20px}#c{position:absolute;direction:rtl;inset-inline-start:5px;top:0;inline-size:20px;block-size:10px;background:blue}</style><div id=a></div><div id=p><div id=b></div></div><div id=q><div id=c></div></div>";
    let f = lay(html, 400.0);
    assert_eq!(rect(&f, RED), Some([0.0, 0.0, 80.0, 20.0]));
    assert_eq!(rect(&f, GREEN), Some([60.0, 20.0, 40.0, 70.0]));
    assert_eq!(rect(&f, (0, 0, 255)), Some([295.0, 150.0, 20.0, 10.0]));
}

#[test]
fn logical_important_geometry_matches_chrome() {
    let html = "<style>body{margin:0}#p{position:relative;width:100px;height:80px}#x{position:absolute;width:40px!important;inline-size:52px !IMPORTANT;direction:rtl!important;direction:ltr ! IMPORTANT;inset-inline-start:5px;top:7px;block-size:10px;background:red}</style><div id=p><div id=x></div></div>";
    let layout = lay(html, 400.0);
    assert_eq!(rect(&layout, RED), Some([5.0, 7.0, 52.0, 10.0]));
}
