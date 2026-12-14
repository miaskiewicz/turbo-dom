//! Mouse offset/layer coordinates derived from the event target (miaskiewicz/turbo-dom#606).
//!
//! Every MouseEvent coordinate is a WebIDL `long`. Chrome converts the stored double per member:
//! screenX/Y, clientX/Y, x/y and pageX/Y floor; movementX/Y truncate toward zero. `offsetX/Y` are
//! relative to the event target's padding edge (border-box origin + border width) and round (half
//! away from zero); `layerX/Y` are relative to the target's layer origin in document space
//! (border-box edge + page scroll) and floor. A `PointerEvent` keeps its coordinates as fractional
//! doubles — only `layerX/Y` and `movementX/Y` stay integers. The branded DragEvent / PointerEvent
//! / WheelEvent subclasses (turbo-dom#602) inherit the whole surface from `MouseEvent.prototype`.
//!
//! The binding owns no layout engine, so the target origin comes from the embedder geometry seam
//! (`Element.getBoundingClientRect` + `getComputedStyle`): a zero rect in the bare binding — where
//! Chrome's own no-layout path leaves the coordinate at its page-coordinate initializer, so
//! offset = round(client) / layer = floor(client) — and the host's real rect under turbo-surf.
//!
//! Two controls, both source-hashed:
//!   * `mouse_coordinates_chrome158.json` — the geometry-UNAVAILABLE cases (truncation, no target,
//!     detached target, after-dispatch, relatedTarget, subclass inheritance, initMouseEvent). The
//!     bare binding runs the same probe and matches field for field.
//!   * `mouse_geometry_chrome158.json` — the ground truth over LAID-OUT targets. The bare binding
//!     cannot reproduce it by running the probe (no layout), so the second test feeds each case's
//!     recorded client rect + border + scroll back through the binding's seam and asserts the
//!     binding reproduces Chrome's offset/layer. The `transform` / `svg` cases need Chrome's
//!     inverse-transform / SVG-root mapping, which an axis-aligned rect cannot express (the
//!     embedder's richer-seam half), so the test asserts the rect seam DIVERGES there.

use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

macro_rules! run_probe {
    ($scope:expr, $probe:expr) => {{
        let source = v8::String::new($scope, $probe).unwrap();
        let result = v8::Script::compile($scope, source, None)
            .and_then(|script| script.run($scope))
            .unwrap_or_else(|| panic!("{}", thrown($scope.exception(), $scope)));
        let text = result.to_rust_string_lossy($scope);
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    }};
}

/// The geometry-unavailable surface the probe captures agrees with Chrome 158, field for field:
/// per-member long conversion (floor vs truncate), the page-coordinate fallback for offset/layer
/// when there is no box, and the branded subclasses' inheritance of all of it.
#[test]
fn mouse_coordinates_match_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let actual = run_probe!(scope, include_str!("mouse_coordinates_probe.js"));
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("mouse_coordinates_chrome158.json")).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("mouse_coordinates_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(expected["browser"].as_str().unwrap(), "158.0.8127.107");
    let actual_map = actual.as_object().unwrap();
    let expected_map = expected["result"].as_object().unwrap();
    for (section, value) in expected_map {
        assert_eq!(actual_map.get(section), Some(value), "section {section}");
    }
    assert_eq!(&actual, &expected["result"]);
    reset();
}

// Replays each laid-out case from the geometry control through the binding's geometry seam: it
// mocks the target's getBoundingClientRect to Chrome's recorded border-box rect, sets the recorded
// border widths (so getComputedStyle resolves the padding-edge offset), emulates the recorded page
// scroll, and dispatches a MouseEvent and a PointerEvent at the recorded client point. It returns
// the binding's offset/layer for every case so the Rust side can compare against Chrome's.
const GEOMETRY_HARNESS: &str = r#"(() => {
  const ctrl = JSON.parse(globalThis.__geoControlJSON).result, doc = document, out = {};
  function target(c) {
    const el = doc.createElement('div');
    const r = c.rect, right = r.left + r.width, bottom = r.top + r.height;
    el.getBoundingClientRect = () => ({ left: r.left, top: r.top, width: r.width, height: r.height, right, bottom, x: r.left, y: r.top });
    const b = c.border || { left: 0, top: 0 };
    if (b.left || b.top) { el.style.borderStyle = 'solid'; el.style.borderLeftWidth = b.left + 'px'; el.style.borderTopWidth = b.top + 'px'; }
    doc.body.appendChild(el);
    return el;
  }
  function fire(el, name, Ctor, clientX, clientY) {
    let seen = null;
    el.addEventListener(name, (ev) => { seen = { offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY, clientX: ev.clientX, border: getComputedStyle(el).getPropertyValue('border-left-width') }; });
    el.dispatchEvent(new Ctor(name, { clientX, clientY, bubbles: true }));
    return seen;
  }
  for (const name of ['positioned', 'fracOrigin', 'nested', 'scrolled', 'transform', 'svg']) {
    const c = ctrl[name];
    globalThis.scrollX = c.scrollX || 0; globalThis.scrollY = c.scrollY || 0;
    const el = target(c);
    out[name] = { mouse: fire(el, 'm-' + name, MouseEvent, c.clientX, c.clientY), pointer: fire(el, 'p-' + name, PointerEvent, c.clientX, c.clientY) };
    globalThis.scrollX = 0; globalThis.scrollY = 0;
  }
  // related: offset must ignore relatedTarget; dispatch WITH a relatedTarget and compare to seen.
  const rc = ctrl.related, rel = doc.createElement('div'), relEl = target({ rect: rc.rect, border: { left: 0, top: 0 } });
  let relSeen = null;
  relEl.addEventListener('m-related', (ev) => { relSeen = { offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY, related: ev.relatedTarget === rel }; });
  relEl.dispatchEvent(new MouseEvent('m-related', { clientX: rc.clientX, clientY: rc.clientY, relatedTarget: rel, bubbles: true }));
  out.related = relSeen;
  return JSON.stringify(out);
})()"#;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-3
}

fn num(v: &serde_json::Value, key: &str) -> f64 {
    v.get(key).and_then(serde_json::Value::as_f64).unwrap()
}

/// The target-relative formula reproduces Chrome 158 for every untransformed laid-out case when fed
/// Chrome's measured geometry: a bordered/padded box, a sub-pixel origin (offset rounds while layer
/// floors the same delta), a nested box (own box, not the offset parent's), a scrolled box (layer
/// subtracts the page scroll, offset does not), and relatedTarget not moving the origin. Mouse
/// offsets are integers and match exactly; a PointerEvent keeps fractional offsets (Chrome maps them
/// through a float32 local point, so compare within 1e-3) and still floors layer. The transform and
/// SVG cases need Chrome's richer local-point mapping, so the rect seam is asserted to DIVERGE.
#[test]
fn mouse_geometry_target_relative_matches_chrome158() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);

    let control_json = include_str!("mouse_geometry_chrome158.json");
    let expected: serde_json::Value = serde_json::from_str(control_json).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!("mouse_geometry_probe.js"))
        ),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(expected["browser"].as_str().unwrap(), "158.0.8127.107");
    let control = &expected["result"];

    // Inject the control and run the replay harness in the binding.
    {
        let key = v8::String::new(scope, "__geoControlJSON").unwrap();
        let val = v8::String::new(scope, control_json).unwrap();
        let global = scope.get_current_context().global(scope);
        global.set(scope, key.into(), val.into());
    }
    let actual = run_probe!(scope, GEOMETRY_HARNESS);

    // Untransformed cases: every offset/layer matches Chrome (within float32 epsilon for pointer).
    for name in ["positioned", "fracOrigin", "nested", "scrolled"] {
        for kind in ["mouse", "pointer"] {
            let got = &actual[name][kind];
            let want = &control[name][kind];
            for axis in ["offsetX", "offsetY", "layerX", "layerY"] {
                assert!(
                    close(num(got, axis), num(want, axis)),
                    "{name}.{kind}.{axis}: binding {} vs chrome {}",
                    num(got, axis),
                    num(want, axis)
                );
            }
        }
        // Chrome floors the mouse coordinates to integers; the binding does too.
        assert_eq!(
            num(&actual[name]["mouse"], "offsetX").fract(),
            0.0,
            "{name} mouse offset is integral"
        );
    }
    // A PointerEvent keeps the fractional local point; a MouseEvent over the same box rounds it.
    assert!(
        num(&actual["positioned"]["pointer"], "offsetX").fract() != 0.0,
        "pointer keeps fractions"
    );
    assert_eq!(num(&actual["positioned"]["mouse"], "offsetX"), 46.0);

    // relatedTarget does not move the origin.
    let rel = &actual["related"];
    assert!(rel["related"].as_bool().unwrap(), "relatedTarget observed");
    let rel_want = &control["related"]["seen"];
    for axis in ["offsetX", "offsetY", "layerX", "layerY"] {
        assert!(close(num(rel, axis), num(rel_want, axis)), "related.{axis}");
    }

    // Transform and SVG need the embedder's local-point seam: the axis-aligned rect seam cannot
    // reproduce Chrome's inverse-transform / SVG-root mapping, so it must visibly diverge here.
    for name in ["transform", "svg"] {
        let got = num(&actual[name]["mouse"], "offsetX");
        let want = num(&control[name]["mouse"], "offsetX");
        assert!(
            (got - want).abs() > 1.0,
            "{name}: rect seam ({got}) is expected to diverge from Chrome's mapped offset ({want})"
        );
    }
    reset();
}
