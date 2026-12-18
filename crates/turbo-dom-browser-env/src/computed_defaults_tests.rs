//! turbo-surf#36 items 1-2: `getComputedStyle` reports Chrome's computed `display` / `position`
//! / `visibility` for properties no author rule sets (UA display per element, blockification,
//! `[hidden]`, dialog / popover positions, CSS-wide keywords), and the document carries no
//! injected `<title>`. Checked against the Chrome 156 control (`computed_defaults_probe.js` +
//! `computed_defaults_cases.json` -> `computed_defaults_chrome156.json`, recorded by
//! scripts/select-element-chrome-control.mjs), every case and section. Case `dialog-top-layer`
//! (turbo-dom#30) covers modal dialogs, the top layer and `::backdrop`; `pseudo-elements` and
//! `pseudo-ua` (turbo-dom#47) the `pseudoElt` argument and the UA-styled pseudo-elements;
//! `form-control-fonts` (turbo-dom#61) form control fonts; `fullscreen` (turbo-dom#58, async,
//! with simulated user activation) the fullscreen top layer.
use super::*;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("computed_defaults_probe.js");
const CASES: &[u8] = include_bytes!("computed_defaults_cases.json");
const CONTROL: &str = include_str!("computed_defaults_chrome156.json");

/// The probe page's user activation: `__cdpGesture()` (the collector's trusted CDP click)
/// sets `__probeActivation`, which consuming APIs clear.
fn probe_activation(
    scope: &mut v8::PinScope,
    document: v8::Local<v8::Object>,
    query: ActivationQuery,
) -> bool {
    let context = document.get_creation_context(scope).expect("page document");
    let global = context.global(scope);
    let key = v8::String::new(scope, "__probeActivation").unwrap();
    let active = global
        .get(scope, key.into())
        .is_some_and(|value| value.is_true());
    match query {
        ActivationQuery::Transient | ActivationQuery::HistoryAction | ActivationQuery::Sticky => {
            active
        }
        ActivationQuery::ConsumeTransient | ActivationQuery::ConsumeHistoryAction => {
            let inactive = v8::Boolean::new(scope, false);
            global.set(scope, key.into(), inactive.into());
            true
        }
        ActivationQuery::CrossOriginFrame => false,
        ActivationQuery::FullscreenAllowed => true,
    }
}

/// Run the probe over `html`; an async case (`fullscreen`) settles over a FIFO task queue
/// standing in for timers, with `__cdpGesture()` granting user activation.
fn probe(html: &str) -> serde_json::Value {
    run(html, PROBE)
}

/// Run `source` (an expression, possibly a promise) in `html` with the probe harness.
fn run(html: &str, source: &str) -> serde_json::Value {
    run_with(html, source, "")
}

/// [`run`] after `engine` ran as an engine script (`__tsNs` is the realm's namespace): the
/// stand-in embedder's hooks.
fn run_with(html: &str, source: &str, engine: &str) -> serde_json::Value {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(scope, html);
    set_activation_host(context, probe_activation);
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.innerWidth=1024;globalThis.innerHeight=768;\
         globalThis.__tasks=[];globalThis.setTimeout=callback=>{__tasks.push(callback);return __tasks.length};\
         globalThis.__cdpGesture=()=>{globalThis.__probeActivation=true;__tasks.push(()=>__cdpGestureDone());};",
    );
    capture_popover_scheduler(scope);
    if !engine.is_empty() {
        crate::browser_env::run_js_checked(scope, engine);
    }
    let code = format!(
        "Promise.resolve({}).then(JSON.stringify)",
        source.trim().trim_end_matches(';')
    );
    let code = v8::String::new(scope, &code).unwrap();
    v8::tc_scope!(let scope, scope);
    let promise = v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .and_then(|value| v8::Local::<v8::Promise>::try_from(value).ok())
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)));
    let step = v8::String::new(scope, "__tasks.length&&__tasks.shift()()").unwrap();
    let step = v8::Script::compile(scope, step, None).unwrap();
    for _ in 0..100_000 {
        scope.perform_microtask_checkpoint();
        if promise.state() != v8::PromiseState::Pending {
            break;
        }
        step.run(scope);
    }
    let value = promise.result(scope).to_rust_string_lossy(scope);
    assert_eq!(promise.state(), v8::PromiseState::Fulfilled, "{value}");
    branch_coverage::save(scope);
    reset();
    serde_json::from_str(&value).unwrap()
}

/// Flatten `value` into `path = json` rows so a mismatch names the element and property
/// (array items by index).
fn rows(prefix: &str, value: &serde_json::Value, out: &mut Vec<(String, String)>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                rows(&format!("{prefix}.{key}"), value, out);
            }
        }
        serde_json::Value::Array(items) => {
            out.push((format!("{prefix}.length"), items.len().to_string()));
            for (index, value) in items.iter().enumerate() {
                rows(&format!("{prefix}.{index}"), value, out);
            }
        }
        _ => out.push((prefix.to_owned(), value.to_string())),
    }
}

/// Every control row of the cases `select` keeps, as `path: binding …, chrome …` mismatches.
fn mismatches(select: impl Fn(&str) -> bool) -> Vec<String> {
    let control: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    // Recorded by the frozen headless shell (156.0.8078.47) since turbo-dom#305, which reports
    // itself as HeadlessChrome.
    let browser = control["browser"].as_str().unwrap();
    assert!(browser.starts_with("Chrome/156.") || browser.starts_with("HeadlessChrome/156."));
    assert_eq!(control["errors"], serde_json::json!([]));
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(PROBE.as_bytes()))
    );
    assert_eq!(
        control["casesSha256"],
        format!("{:x}", Sha256::digest(CASES))
    );
    let cases: serde_json::Value = serde_json::from_slice(CASES).unwrap();
    let mut found = Vec::new();
    for (index, case) in cases.as_array().unwrap().iter().enumerate() {
        let id = case["id"].as_str().unwrap();
        let expected = &control["result"][index];
        assert_eq!(expected["id"], case["id"]);
        if !select(id) {
            continue;
        }
        let actual = probe(case["html"].as_str().unwrap());
        let (mut want, mut got) = (Vec::new(), Vec::new());
        rows(id, &expected["result"], &mut want);
        rows(id, &actual, &mut got);
        let got: std::collections::BTreeMap<_, _> = got.into_iter().collect();
        found.extend(want.into_iter().filter_map(|(path, value)| {
            let binding = got.get(&path).map_or("<missing>", String::as_str);
            (binding != value).then(|| format!("{path}: binding {binding}, chrome {value}"))
        }));
    }
    found
}

#[test]
fn computed_defaults_and_head_match_chrome156_control() {
    let found = mismatches(|id| {
        !matches!(
            id,
            "dialog-top-layer"
                | "pseudo-elements"
                | "pseudo-ua-forms"
                | "pseudo-ua"
                | "form-control-fonts"
                | "fullscreen"
                | "unset-properties"
                | "css-wide-keywords"
                | "used-size"
                | "transform-resolution"
        )
    });
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#30: show() vs showModal() vs close(), `:modal`, the top-layer position rule and
/// `::backdrop` reads (case `dialog-top-layer`).
#[test]
fn dialog_top_layer_matches_chrome156_control() {
    let found = mismatches(|id| id == "dialog-top-layer");
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#47: `getComputedStyle(el, pseudoElt)` — `::before` / `::after` (legacy and bare
/// forms, escapes, comments), invalid pseudo-elements (empty declaration), strings without a
/// leading colon (the element), disconnected elements, live reads (case `pseudo-elements`).
#[test]
fn pseudo_elements_match_chrome156_control() {
    let found = mismatches(|id| id == "pseudo-elements");
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#47: the UA-styled pseudo-elements (`::marker`, `::placeholder`, `::first-line`,
/// `::first-letter`, `::selection` and the other highlights, `::file-selector-button`,
/// `::details-content`, `::checkmark`, `::picker-icon`, `::picker(select)`,
/// `::scroll-marker-group`, `::column`, `::view-transition*`, `::-webkit-scrollbar*`,
/// `::scroll-button()`): Chrome's UA values, the author properties each accepts, inheritance
/// (highlights from the parent's highlight), and the forms that read blank or the element
/// (case `pseudo-ua`).
#[test]
fn pseudo_element_ua_styles_match_chrome156_control() {
    let found = mismatches(|id| id == "pseudo-ua");
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#47: every `pseudoElt` form Chrome 156 accepts — computed, blank (`::scroll-marker`,
/// invalid arguments, pseudo-classes after the pseudo-element) or the element's own style
/// (`::cue`, unknown `-webkit-` / `-internal-` names) — on a div, a list item and an input
/// (case `pseudo-ua-forms`).
#[test]
fn pseudo_element_forms_match_chrome156_control() {
    let found = mismatches(|id| id == "pseudo-ua-forms");
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#61: input (every type), select, textarea and button compute html.css's
/// `font: -webkit-small-control` (13.3333px Arial; monospace for textarea and the date / time
/// inputs), optgroup is bolder, author rules win (case `form-control-fonts`).
#[test]
fn form_control_fonts_match_chrome156_control() {
    let found = mismatches(|id| id == "form-control-fonts");
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#58: requestFullscreen() / exitFullscreen() with and without user activation,
/// the fullscreen stack, `:fullscreen` / `:modal` / `:-webkit-full-screen(-ancestor)`, the
/// `:not(:root):fullscreen` UA values, the black fixed `::backdrop`, fullscreenchange /
/// fullscreenerror, the root element, removal, a dialog, a shadow tree (case `fullscreen`).
#[test]
fn fullscreen_matches_chrome156_control() {
    let found = mismatches(|id| id == "fullscreen");
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#305: properties no rule sets compute to Chrome's initial value, the inherited
/// value or html.css's (body margin, p / ul / h1 margins, ul padding, li list style, h1 / b
/// weights), with currentcolor resolved; a detached element still reads "" (case
/// `unset-properties`).
#[test]
fn unset_properties_match_chrome156_control() {
    let found = mismatches(|id| id == "unset-properties");
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#317: a CSS-wide keyword computes to the value it selects — `initial` the
/// initial value (currentcolor: the element's color; a border width 0px while its style is
/// none), `inherit` the parent's computed value, `unset` either by whether the property
/// inherits, `revert` html.css's value — from inline and rule declarations in any case
/// (case `css-wide-keywords`).
#[test]
fn css_wide_keywords_match_chrome156_control() {
    let found = mismatches(|id| id == "css-wide-keywords");
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The `used-size` rows (`used.*`, `usedDetached`) of the probe's result against the
/// control's, as mismatches; `usedBoxes` (Chrome's layout facts) is only the stand-in
/// embedder's input (`BOXES` in `engine`).
fn used_size_mismatches(engine: &str, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let control: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    let cases: serde_json::Value = serde_json::from_slice(CASES).unwrap();
    let index = cases
        .as_array()
        .unwrap()
        .iter()
        .position(|case| case["id"] == "used-size")
        .unwrap();
    let expected = &control["result"][index]["result"];
    let actual = run_with(
        cases[index]["html"].as_str().unwrap(),
        PROBE,
        &engine.replace("BOXES", &expected["usedBoxes"].to_string()),
    );
    let mut found = Vec::new();
    for key in ["used", "usedDetached"] {
        let (mut want, mut got) = (Vec::new(), Vec::new());
        rows(key, &expected[key], &mut want);
        rows(key, &actual[key], &mut got);
        let got: std::collections::BTreeMap<_, _> = got.into_iter().collect();
        found.extend(want.into_iter().filter(|(path, _)| keep(path)).filter_map(
            |(path, value)| {
                let binding = got.get(&path).map_or("<missing>", String::as_str);
                (binding != value).then(|| format!("{path}: binding {binding}, chrome {value}"))
            },
        ));
    }
    found
}

/// turbo-dom#316: with the embedder's layout (`__tsNs.layoutUsedSize`, here answering
/// Chrome's own boxes from the control's `usedBoxes`), width / height read Chrome's used
/// value of a rendered box — the content or border box by box-sizing, serialized like Blink
/// (`%g`: 261.297px, 5.32812px) — and the computed value where Chrome reports it: display
/// none (also inside a display:none ancestor: no box) / contents, inline non-replaced
/// elements, SVG children other than rect / image / foreignObject; "" disconnected
/// (case `used-size`).
#[test]
fn used_sizes_match_chrome156_control_with_embedder_layout() {
    let found = used_size_mismatches(
        "const boxes = BOXES; __tsNs.layoutUsedSize = (el) => boxes[el.id] ?? null;",
        |_| true,
    );
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#316 without a layout: the rows that need no box (the computed value Chrome
/// reports for display none / contents, inline non-replaced elements and SVG children,
/// declared sizes of unclamped boxes, "" disconnected) still match, also when the embedder's
/// layout throws or answers no box (the computed value); without a layout a rendered box's
/// undeclared size stays "" (no used value to report) and a percentage resolves against a px
/// ancestor.
#[test]
fn used_sizes_without_a_layout_report_computed_values() {
    let known = |path: &str| {
        let id = path.split('.').nth(1).unwrap_or("");
        path.starts_with("usedDetached")
            || matches!(
                id,
                "fixed"
                    | "padded"
                    | "borderBox"
                    | "none"
                    | "noneAuto"
                    | "contents"
                    | "inline"
                    | "inlineSized"
                    | "usedSize"
                    | "svgG"
                    | "svgInner"
            )
    };
    for engine in [
        "",
        "__tsNs.layoutUsedSize = () => { throw Error('layout'); };",
        "__tsNs.layoutUsedSize = () => 7;",
        "__tsNs.layoutUsedSize = () => [NaN, NaN, NaN, NaN];",
    ] {
        let found = used_size_mismatches(engine, known);
        assert!(
            found.is_empty(),
            "{engine}: {} mismatches:\n{}",
            found.len(),
            found.join("\n")
        );
    }
    let value = run(
        "<!doctype html><body><div id=a></div><div style='width:200px'><div id=b style='width:10%'></div></div></body>",
        "['a', 'b'].map((id) => { const s = getComputedStyle(document.getElementById(id)); return [s.width, s.height]; })",
    );
    assert_eq!(value, serde_json::json!([["", ""], ["20px", ""]]));
}

/// turbo-dom#316: a returned declaration reads the used size from the embedder's layout on
/// every access, so a layout change shows without a DOM change.
#[test]
fn used_sizes_follow_the_embedder_layout_live() {
    let value = run_with(
        "<!doctype html><body><div id=a></div></body>",
        "(() => { const s = getComputedStyle(document.getElementById('a')), rows = [s.width];
          globalThis.__size = 12.5; rows.push(s.width, s.height); return rows; })()",
        "__tsNs.layoutUsedSize = () => { const v = globalThis.__size ?? 100; return [v, v, v, v]; };",
    );
    assert_eq!(value, serde_json::json!(["100px", "12.5px", "12.5px"]));
}

/// The `transform-resolution` row (`transform.*`) of the probe's result against the
/// control's, as mismatches; `transformBoxes` (Chrome's layout facts) is only the stand-in
/// embedder's input (`BOXES` in `engine`).
fn transform_mismatches(engine: &str, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let control: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    let cases: serde_json::Value = serde_json::from_slice(CASES).unwrap();
    let index = cases
        .as_array()
        .unwrap()
        .iter()
        .position(|case| case["id"] == "transform-resolution")
        .unwrap();
    let expected = &control["result"][index]["result"];
    let actual = run_with(
        cases[index]["html"].as_str().unwrap(),
        PROBE,
        &engine.replace("BOXES", &expected["transformBoxes"].to_string()),
    );
    let mut found = Vec::new();
    for key in ["transform", "transformCamel", "transformDetached"] {
        let (mut want, mut got) = (Vec::new(), Vec::new());
        rows(key, &expected[key], &mut want);
        rows(key, &actual[key], &mut got);
        let got: std::collections::BTreeMap<_, _> = got.into_iter().collect();
        found.extend(want.into_iter().filter(|(path, _)| keep(path)).filter_map(
            |(path, value)| {
                let binding = got.get(&path).map_or("<missing>", String::as_str);
                (binding != value).then(|| format!("{path}: binding {binding}, chrome {value}"))
            },
        ));
    }
    found
}

/// turbo-dom#353: `transform` computes to the resolved matrix() / matrix3d() / none like
/// Chrome 156. With the embedder's layout (`__tsNs.layoutUsedSize`, here answering Chrome's
/// own boxes from the control's `transformBoxes` so percentage translates resolve against
/// the border box), every 2D function list serializes as `matrix(a, b, c, d, e, f)` with six
/// Blink-%g values, and any 3D function (`translate3d`, `rotateX`/`Y`, `matrix3d`,
/// `perspective`, ...) as `matrix3d(16 column-major values)`. `none`, a disconnected element
/// and an unparented host element compute to `none`. em resolves against the font size the
/// embedder reports as the fifth box entry.
#[test]
fn transform_matches_chrome156_control_with_embedder_layout() {
    let found = transform_mismatches(
        "const boxes = BOXES; __tsNs.layoutUsedSize = (el) => boxes[el.id] ?? null;",
        |_| true,
    );
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// turbo-dom#374: `getComputedStyle` canonicalizes named colors in every `<color>` longhand
/// (not just `color`) to Chrome 156's rgb() / rgba() form, so `background-color: red` reads
/// back as `rgb(255, 0, 0)` and `border-top-color: blue` as `rgb(0, 0, 255)`.
#[test]
fn computed_colors_canonicalize_named_values_to_rgb() {
    let value = run(
        "<!doctype html><body><div id=c style='background-color:red;border-top-color:blue;outline-color:lime;caret-color:orange;text-decoration-color:fuchsia'></div></body>",
        "(() => { const s = getComputedStyle(document.getElementById('c'));
          return [s.backgroundColor, s.borderTopColor, s.outlineColor, s.caretColor, s.textDecorationColor,
                  s.getPropertyValue('background-color'), s.getPropertyValue('border-top-color')]; })()",
    );
    assert_eq!(
        value,
        serde_json::json!([
            "rgb(255, 0, 0)",
            "rgb(0, 0, 255)",
            "rgb(0, 255, 0)",
            "rgb(255, 165, 0)",
            "rgb(255, 0, 255)",
            "rgb(255, 0, 0)",
            "rgb(0, 0, 255)"
        ])
    );
}

/// turbo-dom#373: `em` in a transform resolves against the layout's reported font size
/// (`layoutUsedSize(el)[4]`), not the element's declared `font-size`. An element that
/// inherits its font-size has no declared value on itself, so without reading the layout's
/// font size the resolver would fall back to Chrome's initial 16 and produce the wrong
/// translation. Chrome 156 gives `matrix(1, 0, 0, 1, 24, 0)` for `translateX(2em)` on a
/// child whose inherited font-size is 12px.
#[test]
fn transform_em_resolves_against_layout_reported_font_size() {
    let value = run_with(
        "<!doctype html><body style='font-size:12px'><div id=c style='transform:translateX(2em)'></div></body>",
        "getComputedStyle(document.getElementById('c')).transform",
        "__tsNs.layoutUsedSize = (el) => el.id === 'c' ? [100, 50, 100, 50, 12] : null;",
    );
    assert_eq!(value, serde_json::json!("matrix(1, 0, 0, 1, 24, 0)"));
}

/// turbo-dom#353 without a layout: the rows that need no box — none / an initial transform,
/// non-percentage function lists, disconnected / host-only elements — still match. A
/// percentage translate stays as the declared text, as Chrome also cannot resolve it before
/// layout.
#[test]
fn transform_without_a_layout_resolves_non_percentage_lists() {
    let known = |path: &str| {
        let id = path.split('.').nth(1).unwrap_or("");
        path.starts_with("transformDetached")
            || matches!(
                id,
                "none"
                    | "page"
                    | "x1"
                    | "x2"
                    | "x3"
                    | "x4"
                    | "x5"
                    | "x6"
                    | "x9"
                    | "x10"
                    | "x11"
                    | "xform"
            )
    };
    for engine in [
        "",
        "__tsNs.layoutUsedSize = () => { throw Error('layout'); };",
        "__tsNs.layoutUsedSize = () => 7;",
        "__tsNs.layoutUsedSize = () => null;",
    ] {
        let found = transform_mismatches(engine, known);
        assert!(
            found.is_empty(),
            "{engine}: {} mismatches:\n{}",
            found.len(),
            found.join("\n")
        );
    }
}

/// turbo-test#125: a reused computed style follows the viewport: the fullscreen element's width /
/// height are the viewport's, so a resize changes them although the document did not change.
#[test]
fn computed_style_reuse_follows_viewport_changes() {
    let value = run(
        "<!doctype html><body><div id=f>f</div></body>",
        r"(async () => {
          const f = document.getElementById('f'), retained = getComputedStyle(f), rows = [];
          const read = () => rows.push([getComputedStyle(f).width, retained.width, retained.height]);
          read();
          await new Promise((done) => { globalThis.__cdpGestureDone = done; __cdpGesture('click'); });
          await f.requestFullscreen();
          read(); read();
          innerWidth = 800; innerHeight = 600; read();
          await document.exitFullscreen();
          read();
          return rows;
        })()",
    );
    assert_eq!(
        value,
        serde_json::json!([
            ["", "", ""],
            ["1024px", "1024px", "768px"],
            ["1024px", "1024px", "768px"],
            ["800px", "800px", "600px"],
            ["", "", ""]
        ])
    );
}

/// turbo-test#227: an element with a running transition reuses its cascaded declarations only
/// while its top layer holds: entering fullscreen adds the fullscreen UA values and leaving
/// drops them, though neither moves the tree version (Chrome 156: fixed / 0px, then static).
#[test]
fn a_transitioning_element_follows_fullscreen() {
    let value = run(
        "<!doctype html><head><style>.v { transition: opacity 100s linear; opacity: 1 } .v.dim { opacity: 0.5 }</style></head><body><div class=v id=f>f</div></body>",
        r"(async () => {
          const f = document.getElementById('f'), rows = [];
          const read = () => { const s = getComputedStyle(f); rows.push([s.position, s.top, s.opacity]); };
          getComputedStyle(f).opacity; f.classList.add('dim'); read(); read();
          await new Promise((done) => { globalThis.__cdpGestureDone = done; __cdpGesture('click'); });
          await f.requestFullscreen();
          read(); read();
          await document.exitFullscreen();
          read();
          return rows;
        })()",
    );
    assert_eq!(
        value,
        serde_json::json!([
            ["static", "auto", "1"],
            ["static", "auto", "1"],
            ["fixed", "0px", "1"],
            ["fixed", "0px", "1"],
            ["static", "auto", "1"]
        ])
    );
}

/// The stand-in embedder answers from `__probeActivation`; consuming clears it.
#[test]
fn probe_activation_answers_from_the_gesture_flag() {
    super::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>");
    let code = v8::String::new(scope, "globalThis.__probeActivation = true; document").unwrap();
    let document = v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap();
    let document = v8::Local::<v8::Object>::try_from(document).unwrap();
    let mut answers = Vec::new();
    for query in [
        ActivationQuery::Transient,
        ActivationQuery::HistoryAction,
        ActivationQuery::CrossOriginFrame,
        ActivationQuery::FullscreenAllowed,
        ActivationQuery::ConsumeTransient,
        ActivationQuery::Transient,
        ActivationQuery::ConsumeHistoryAction,
    ] {
        answers.push(probe_activation(scope, document, query));
    }
    assert_eq!(answers, [true, true, false, true, true, false, true]);
    reset();
}

#[test]
fn hidden_controls_use_attribute_ua_display_without_overriding_authors() {
    let value = run(
        "<button id=own hidden>hidden</button><div hidden><button id=child>child</button></div><button id=override hidden style='display:block'>visible</button>",
        "['own','child','override'].map(id => getComputedStyle(document.getElementById(id)).display)",
    );
    assert_eq!(value, serde_json::json!(["none", "inline-block", "block"]));
}
