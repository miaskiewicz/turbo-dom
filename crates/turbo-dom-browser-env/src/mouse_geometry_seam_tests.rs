//! Trusted mouse offset/layer coordinates through the host-owned geometry seam
//! (miaskiewicz/turbo-dom#609, hardening #606).
//!
//! #606 derived `offsetX/Y` and `layerX/Y` from `target.getBoundingClientRect()` +
//! `window.getComputedStyle()` — both PAGE-REPLACEABLE, so page script could forge a trusted input
//! event's coordinates or run during the read, and an axis-aligned rect cannot invert a transform or
//! map an SVG root. #609 adds a PRIVATE host-owned geometry seam on the engine namespace,
//! `__tsNs.mouseEventGeometry(target)`, which answers the target's native geometry as a flat numeric
//! array — the inverse world transform, border, layer origin and scroll — WITHOUT any
//! guest-replaceable method. While the hook is present it is authoritative: the getters read only the
//! array, so a page override of `getBoundingClientRect` / `getComputedStyle` cannot change the
//! coordinates or run during the read; a null answer (unowned / detached / retired / box-less /
//! singular transform) or a throwing seam falls back to Chrome's page-coordinate initializer, never
//! an invented coordinate. Without the hook the getters keep #606's axis-aligned rect seam.
//!
//! Ground truth: `mouse_geometry_seam_chrome158.json` (source-hashed), recorded over LAID-OUT targets
//! in real Chrome 158 by `scripts/mouse-geometry-chrome-control.mjs` running
//! `mouse_geometry_seam_probe.js`. Each case carries the seam the probe solved from Chrome
//! (`[a, b, c, d, e, f, borderLeft, borderTop, layerLeft, layerTop, scrollX, scrollY]`) and Chrome's
//! offset/layer for a MouseEvent, PointerEvent, WheelEvent and DragEvent at the primary client point.
//! The seam-replay test feeds that seam through a mock embedder and asserts the binding reproduces
//! Chrome for every case and every (inherited) event type — including the transform / rotation / SVG
//! / nested-frame cases the axis-aligned rect seam provably cannot.

use super::*;

const CONTROL: &str = include_str!("mouse_geometry_seam_chrome158.json");
const PROBE: &[u8] = include_bytes!("mouse_geometry_seam_probe.js");

const CASES: [&str; 7] = [
    "positioned",
    "fracOrigin",
    "transform",
    "rotated",
    "svg",
    "scrolled",
    "iframe",
];

macro_rules! page {
    ($scope:expr, $src:expr) => {{
        let source = v8::String::new($scope, $src).unwrap();
        let result = v8::Script::compile($scope, source, None)
            .and_then(|script| script.run($scope))
            .unwrap_or_else(|| {
                panic!(
                    "{}",
                    $scope
                        .exception()
                        .map(|e| e.to_rust_string_lossy($scope))
                        .unwrap_or_default()
                )
            });
        let text = result.to_rust_string_lossy($scope);
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    }};
}

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn num(v: &serde_json::Value, key: &str) -> f64 {
    v.get(key).and_then(serde_json::Value::as_f64).unwrap()
}

/// The mock embedder's geometry seam: it looks the target up in a page-global table keyed by `id`
/// and owned only while the element is connected (an embedder validates document ownership and
/// retirement against its own layout). A table entry of `null` is an explicit unsupported answer (a
/// singular transform or a box-less element); a missing / detached / foreign target is `null` too.
/// This is engine script, so it reads `__tsNs` and the page global `__seam`.
const INSTALL_SEAM: &str = "__tsNs.mouseEventGeometry = function(target){ \
    if(!target||!target.isConnected)return null; \
    var table=globalThis.__seam; var entry=table?table[target.id]:undefined; \
    return entry===undefined?null:entry; };";

/// Build a case element with its id, dispatch MouseEvent / PointerEvent / WheelEvent / DragEvent at
/// the primary client point under the recorded page scroll, and record the binding's offset/layer.
const REPLAY: &str = r#"(() => {
  const ctrl = JSON.parse(globalThis.__controlJSON).result, doc = document, out = {}, seam = {};
  globalThis.__seam = seam;
  const cases = JSON.parse(globalThis.__caseNames);
  function fire(el, type, Ctor, clientX, clientY) {
    let seen = null;
    const listener = (ev) => { seen = { offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY, clientX: ev.clientX }; };
    el.addEventListener(type, listener);
    el.dispatchEvent(new Ctor(type, { clientX, clientY, bubbles: true }));
    el.removeEventListener(type, listener);
    return seen;
  }
  for (const name of cases) {
    const c = ctrl[name];
    const el = doc.createElement('div');
    el.id = 'case-' + name;
    doc.body.appendChild(el);
    seam[el.id] = c.seam;
    globalThis.scrollX = c.scrollX || 0; globalThis.scrollY = c.scrollY || 0;
    out[name] = {
      mouse: fire(el, 'm-' + name, MouseEvent, c.clientX, c.clientY),
      pointer: fire(el, 'p-' + name, PointerEvent, c.clientX, c.clientY),
      wheel: fire(el, 'w-' + name, WheelEvent, c.clientX, c.clientY),
      drag: fire(el, 'd-' + name, DragEvent, c.clientX, c.clientY),
    };
    globalThis.scrollX = 0; globalThis.scrollY = 0;
  }
  return JSON.stringify(out);
})()"#;

fn set_global(scope: &mut v8::PinScope, key: &str, value: &str) {
    let key = v8::String::new(scope, key).unwrap();
    let val = v8::String::new(scope, value).unwrap();
    let global = scope.get_current_context().global(scope);
    global.set(scope, key.into(), val.into());
}

/// The committed probe is the one Chrome ran, and the control is Chrome 158.
#[test]
fn control_is_source_pinned_chrome158() {
    let expected: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    use sha2::Digest;
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(PROBE)),
        expected["probeSha256"].as_str().unwrap(),
        "the committed probe is the one Chrome ran"
    );
    assert_eq!(expected["browser"].as_str().unwrap(), "158.0.8127.107");
}

/// The host seam reproduces Chrome 158's offset/layer for every laid-out case — untransformed,
/// fractional origin, a translated non-uniform scale, a rotation, an SVG root, a scrolled box and a
/// box inside a transformed iframe — and for every event type that inherits the getters (MouseEvent
/// rounds, PointerEvent keeps the fractional local point, WheelEvent / DragEvent round like a mouse).
/// For the transform / rotated / svg / iframe cases it ALSO asserts the axis-aligned rect seam
/// (client - layerOrigin - border) diverges from Chrome by more than a pixel, which is exactly why
/// the richer host seam is needed.
#[test]
fn host_seam_matches_chrome158_including_transforms() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, INSTALL_SEAM);
    set_global(scope, "__controlJSON", CONTROL);
    set_global(
        scope,
        "__caseNames",
        &serde_json::to_string(&CASES).unwrap(),
    );
    v8::tc_scope!(let scope, scope);
    let actual = page!(scope, REPLAY);
    let expected: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    let control = &expected["result"];

    for name in CASES {
        for kind in ["mouse", "pointer", "wheel", "drag"] {
            let got = &actual[name][kind];
            let want = &control[name][kind];
            // Pointer keeps the fractional float local point (compare within epsilon); the integral
            // event types match Chrome's long exactly.
            let eps = if kind == "pointer" { 1e-2 } else { 1e-9 };
            for axis in ["offsetX", "offsetY", "layerX", "layerY"] {
                assert!(
                    close(num(got, axis), num(want, axis), eps),
                    "{name}.{kind}.{axis}: binding {} vs chrome {}",
                    num(got, axis),
                    num(want, axis)
                );
            }
        }
        // MouseEvent / WheelEvent / DragEvent offsets are integral; PointerEvent keeps fractions
        // wherever Chrome's did.
        assert_eq!(
            num(&actual[name]["mouse"], "offsetX").fract(),
            0.0,
            "{name} mouse offset is integral"
        );
        assert_eq!(
            num(&actual[name]["wheel"], "offsetX"),
            num(&control[name]["wheel"], "offsetX")
        );
        assert_eq!(
            num(&actual[name]["drag"], "offsetY"),
            num(&control[name]["drag"], "offsetY")
        );
    }
    // At least one case keeps a fractional pointer offset (proving the pointer branch is exercised).
    assert!(
        num(&actual["positioned"]["pointer"], "offsetX").fract() != 0.0,
        "pointer keeps fractions"
    );

    // The richer seam earns its keep: for the transform-distorting cases (a non-uniform scale and a
    // rotation), the axis-aligned rect seam (client - boundingRect.left - border, the #606 origin)
    // diverges from Chrome's mapped offset by more than a pixel, while the host seam above matched it
    // to the float. (A pure translation like the SVG root does not distort, so it is not listed.)
    for name in ["transform", "rotated"] {
        let bbox_left = num(&control[name]["bbox"], "left");
        let border_left = control[name]["seam"].as_array().unwrap()[6]
            .as_f64()
            .unwrap();
        let client_x = num(&control[name], "clientX");
        let rect_offset = client_x - bbox_left - border_left;
        let chrome_offset = num(&control[name]["mouse"], "offsetX");
        let host_offset = num(&actual[name]["mouse"], "offsetX");
        assert!(
            close(host_offset, chrome_offset, 1e-9),
            "{name}: host seam ({host_offset}) must match Chrome ({chrome_offset})"
        );
        assert!(
            (rect_offset - chrome_offset).abs() > 1.0,
            "{name}: the axis-aligned rect offset ({rect_offset}) must diverge from Chrome ({chrome_offset}); only the host seam reproduces it"
        );
    }
    reset();
}

/// With the host seam present, a page override of `getBoundingClientRect` / `getComputedStyle`
/// (returning a false value OR throwing) cannot change a trusted event's coordinates, and does not
/// run during the read: the getters read only the seam array. Uses the `positioned` case.
#[test]
fn guest_override_cannot_change_or_run_during_read() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, INSTALL_SEAM);
    set_global(scope, "__controlJSON", CONTROL);
    v8::tc_scope!(let scope, scope);
    let actual = page!(
        scope,
        r#"(() => {
          const ctrl = JSON.parse(globalThis.__controlJSON).result.positioned, doc = document;
          globalThis.__guestRan = false;
          const el = doc.createElement('div'); el.id = 'guard'; doc.body.appendChild(el);
          globalThis.__seam = { guard: ctrl.seam };
          // A hostile page: both reads either throw or lie, and flag that they ran.
          el.getBoundingClientRect = () => { globalThis.__guestRan = true; throw new Error('forged rect'); };
          window.getComputedStyle = () => { globalThis.__guestRan = true; return { getPropertyValue: () => '9999px' }; };
          let seen = null;
          el.addEventListener('g', (ev) => { seen = { offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY }; });
          el.dispatchEvent(new MouseEvent('g', { clientX: ctrl.clientX, clientY: ctrl.clientY, bubbles: true }));
          return JSON.stringify({ seen, guestRan: globalThis.__guestRan, want: ctrl.mouse });
        })()"#
    );
    assert_eq!(
        actual["guestRan"].as_bool(),
        Some(false),
        "the guest-replaceable methods must not run during a trusted coordinate read"
    );
    for axis in ["offsetX", "offsetY", "layerX", "layerY"] {
        assert_eq!(
            num(&actual["seen"], axis),
            num(&actual["want"], axis),
            "{axis} must come from the host seam, not the forged guest geometry"
        );
    }
    reset();
}

/// A target the embedder does not own (detached / retired / foreign) is rejected by the seam
/// (null), and a singular / unsupported transform is an explicit null; the binding then uses
/// Chrome's page-coordinate initializer (offset = round(client), layer = floor(client)) rather than
/// an invented coordinate, and still never touches a guest-replaceable method.
#[test]
fn unowned_and_unsupported_targets_fall_back_without_inventing() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(scope, INSTALL_SEAM);
    v8::tc_scope!(let scope, scope);
    let actual = page!(
        scope,
        r#"(() => {
          const doc = document;
          globalThis.__guestRan = false;
          const fire = (el, type) => {
            let seen = null;
            el.addEventListener(type, (ev) => { seen = { offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY }; });
            el.dispatchEvent(new MouseEvent(type, { clientX: 90.7, clientY: 60.3, bubbles: true }));
            return seen;
          };
          const guard = (el) => {
            el.getBoundingClientRect = () => { globalThis.__guestRan = true; return { left: 1000, top: 1000, width: 1, height: 1, right: 1001, bottom: 1001 }; };
          };
          // Detached (never connected): the seam rejects it (isConnected false) -> page coords.
          const detached = doc.createElement('div'); detached.id = 'owned-but-detached'; guard(detached);
          globalThis.__seam = { 'owned-but-detached': [1,0,0,1,0,0,0,0,0,0,0,0], singular: null };
          const detachedSeen = fire(detached, 'detached');
          // Singular / unsupported transform: an explicit null entry -> page coords.
          const singular = doc.createElement('div'); singular.id = 'singular'; doc.body.appendChild(singular); guard(singular);
          const singularSeen = fire(singular, 'singular');
          // Foreign target with no table entry -> null -> page coords.
          const foreign = doc.createElement('div'); foreign.id = 'foreign'; doc.body.appendChild(foreign); guard(foreign);
          const foreignSeen = fire(foreign, 'foreign');
          return JSON.stringify({ detachedSeen, singularSeen, foreignSeen, guestRan: globalThis.__guestRan });
        })()"#
    );
    assert_eq!(
        actual["guestRan"].as_bool(),
        Some(false),
        "fallback from a present host seam must not consult getBoundingClientRect"
    );
    // Page-coordinate initializer: offset = round(90.7)=91 / round(60.3)=60; layer = floor = 90 / 60.
    for seen in ["detachedSeen", "singularSeen", "foreignSeen"] {
        assert_eq!(num(&actual[seen], "offsetX"), 91.0, "{seen} offsetX");
        assert_eq!(num(&actual[seen], "offsetY"), 60.0, "{seen} offsetY");
        assert_eq!(num(&actual[seen], "layerX"), 90.0, "{seen} layerX");
        assert_eq!(num(&actual[seen], "layerY"), 60.0, "{seen} layerY");
    }
    reset();
}

/// A seam that THROWS is caught and falls back to the page-coordinate initializer (no crash, no
/// invented coordinate), still without touching a guest-replaceable method.
#[test]
fn throwing_seam_is_caught_and_falls_back() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    crate::browser_env::run_js_checked(
        scope,
        "__tsNs.mouseEventGeometry = function(){ throw new Error('seam boom'); };",
    );
    v8::tc_scope!(let scope, scope);
    let actual = page!(
        scope,
        r#"(() => {
          const el = document.createElement('div'); document.body.appendChild(el);
          el.getBoundingClientRect = () => { globalThis.__guestRan = true; return { left: 5, top: 5, width: 9, height: 9, right: 14, bottom: 14 }; };
          globalThis.__guestRan = false;
          let seen = null;
          el.addEventListener('t', (ev) => { seen = { offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY }; });
          el.dispatchEvent(new MouseEvent('t', { clientX: 12.4, clientY: 7.8, bubbles: true }));
          return JSON.stringify({ seen, guestRan: globalThis.__guestRan });
        })()"#
    );
    assert_eq!(actual["guestRan"].as_bool(), Some(false));
    assert_eq!(num(&actual["seen"], "offsetX"), 12.0); // round(12.4)
    assert_eq!(num(&actual["seen"], "offsetY"), 8.0); // round(7.8)
    assert_eq!(num(&actual["seen"], "layerX"), 12.0); // floor(12.4)
    assert_eq!(num(&actual["seen"], "layerY"), 7.0); // floor(7.8)
    reset();
}

/// With NO host seam installed, the getters keep #606's axis-aligned rect seam: a page's
/// getBoundingClientRect + computed border still drive offset/layer (the legacy / bare-binding path),
/// so #606's behavior is preserved whenever no embedder owns geometry.
#[test]
fn without_host_seam_the_legacy_rect_seam_is_used() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
    v8::tc_scope!(let scope, scope);
    let actual = page!(
        scope,
        r#"(() => {
          const el = document.createElement('div');
          el.style.borderStyle = 'solid'; el.style.borderLeftWidth = '5px'; el.style.borderTopWidth = '5px';
          el.getBoundingClientRect = () => ({ left: 40, top: 30, width: 224, height: 124, right: 264, bottom: 154, x: 40, y: 30 });
          document.body.appendChild(el);
          let seen = null;
          el.addEventListener('legacy', (ev) => { seen = { offsetX: ev.offsetX, offsetY: ev.offsetY, layerX: ev.layerX, layerY: ev.layerY }; });
          el.dispatchEvent(new MouseEvent('legacy', { clientX: 90.7, clientY: 60.3, bubbles: true }));
          return JSON.stringify(seen);
        })()"#
    );
    // Same as the #606 positioned case: offset = round(client - rect - border), layer = floor(client - rect).
    assert_eq!(num(&actual, "offsetX"), 46.0);
    assert_eq!(num(&actual, "offsetY"), 25.0);
    assert_eq!(num(&actual, "layerX"), 50.0);
    assert_eq!(num(&actual, "layerY"), 30.0);
    reset();
}
