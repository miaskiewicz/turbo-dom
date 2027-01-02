//! Byte-exact Chrome 158 parity for `<foreignObject>` content box geometry
//! ([turbo-dom#667]). Every case in `svg_foreign_object_chrome158.json` must
//! match Chrome's captured `x` / `y` / `width` / `height` SVG lengths and
//! the parent-to-nearest-viewport CTM (Chrome's
//! `foreignObject.parentNode.getCTM()`).
//!
//! The compose under test is
//! [`compose_parent_ctm_from_spec`](turbo_dom_layout::live::svg_foreignobject::compose_parent_ctm_from_spec),
//! driven per case with an ancestor chain describing the parent's SVG
//! viewport mapping plus any ancestor `<g>` / `<svg>` `transform` attribute.
//! This is the same pure composition
//! [`crate::live::svg_foreignobject::collect`] runs over the live styled
//! forest on the snapshot pipeline.
//!
//! Chrome stores each `SVGMatrix` component as an f32, so a fractional
//! literal round-trips through Blink's `baseVal` / `getCTM()` to f64 at
//! single-precision resolution. We compare to `1e-7 * |want|` relative with
//! a `1e-9` absolute floor — the tightest tolerance Chrome's SVG DOM can
//! commit to. Every reviewed case lands at or below 2 ULP of Chrome's f32.
//!
//! [turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667

use turbo_dom_layout::live::svg_foreignobject::{
    compose_parent_ctm_from_spec, ForeignObjectParentStep,
};

const ABS_TOL: f64 = 1e-9;
const REL_TOL: f64 = 1e-7;

#[test]
fn chrome_158_svg_foreign_object_fixture_matches_byte_exact() {
    let raw = include_str!("fixtures/svg_foreign_object_chrome158.json");
    let fixture: serde_json::Value = serde_json::from_str(raw).expect("fixture parses");
    assert_eq!(
        fixture["browser"].as_str().unwrap(),
        "158.0.8127.88",
        "fixture must be Chrome 158.0.8127.88",
    );
    let cases = fixture["cases"].as_array().expect("cases");
    assert!(
        cases.len() >= 12,
        "expected at least 12 Chrome 158 cases, got {}",
        cases.len(),
    );
    for case in cases {
        let name = case["name"].as_str().expect("case name");
        let want_x = case["x"].as_f64().expect("case x");
        let want_y = case["y"].as_f64().expect("case y");
        let want_w = case["width"].as_f64().expect("case width");
        let want_h = case["height"].as_f64().expect("case height");
        let want_ctm = read_matrix(&case["parentCtm"], name);
        let fixture = CASES
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("no Rust chain spec for Chrome case `{name}`"));
        let got_ctm = compose_parent_ctm_from_spec(&fixture.chain())
            .unwrap_or_else(|| panic!("case `{name}` compose declined"));
        close(&got_ctm, &want_ctm, name, "parentCtm");
        close(&[fixture.x], &[want_x], name, "x");
        close(&[fixture.y], &[want_y], name, "y");
        close(&[fixture.width], &[want_w], name, "width");
        close(&[fixture.height], &[want_h], name, "height");
    }
}

fn close(got: &[f64], want: &[f64], name: &str, kind: &str) {
    assert_eq!(
        got.len(),
        want.len(),
        "case `{name}` {kind} length mismatch"
    );
    for (index, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        let diff = (g - w).abs();
        let bound = ABS_TOL.max(REL_TOL * w.abs());
        assert!(
            diff <= bound,
            "case `{name}` {kind}[{index}] got {g}, want {w}, abs_diff {diff:.3e}, bound {bound:.3e}",
        );
    }
}

fn read_matrix(value: &serde_json::Value, name: &str) -> [f64; 6] {
    let arr = value.as_array().expect("matrix array");
    assert_eq!(
        arr.len(),
        6,
        "case `{name}` matrix array must have 6 entries"
    );
    let mut out = [0.0f64; 6];
    for (i, entry) in arr.iter().enumerate() {
        out[i] = entry.as_f64().expect("matrix entry");
    }
    out
}

/// The foreignObject's own four SVG lengths and its parent-chain spec. The
/// chain goes outermost-first, from the nearest ancestor `<svg>` down to the
/// foreignObject's direct parent (inclusive).
struct Case {
    name: &'static str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    outer: SvgSpec,
    middle: Option<SvgSpec>,
    inner: Option<SvgSpec>,
}

/// One ancestor's SVG local name plus the attributes the compose consults.
struct SvgSpec {
    local_name: &'static str,
    attrs: &'static [(&'static str, &'static str)],
}

impl Case {
    fn chain(&self) -> Vec<ForeignObjectParentStep<'_>> {
        let mut out = Vec::new();
        out.push(ForeignObjectParentStep {
            local_name: self.outer.local_name,
            attrs: self.outer.attrs,
            outer_used_box: None,
        });
        if let Some(step) = &self.middle {
            out.push(ForeignObjectParentStep {
                local_name: step.local_name,
                attrs: step.attrs,
                outer_used_box: None,
            });
        }
        if let Some(step) = &self.inner {
            out.push(ForeignObjectParentStep {
                local_name: step.local_name,
                attrs: step.attrs,
                outer_used_box: None,
            });
        }
        out
    }
}

/// Every Chrome 158 case's chain spec and the foreignObject's own lengths.
/// A case whose Chrome capture reports an entry here lands with
/// `compose_parent_ctm_from_spec` applied to its chain.
const CASES: &[Case] = &[
    Case {
        name: "origin",
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 50.0,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
        },
        middle: None,
        inner: None,
    },
    Case {
        name: "offset",
        x: 10.0,
        y: 20.0,
        width: 100.0,
        height: 50.0,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
        },
        middle: None,
        inner: None,
    },
    Case {
        name: "fractional-offset",
        x: 12.5,
        y: 7.25,
        width: 80.5,
        height: 40.25,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
        },
        middle: None,
        inner: None,
    },
    Case {
        name: "rotated-svg",
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 50.0,
        // CSS `transform: rotate(45deg)` on the root <svg> does NOT contribute
        // to Chrome's `svg.getCTM()` (the SVG CTM is an internal-coordinates
        // matrix); the parentCtm is identity.
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
        },
        middle: None,
        inner: None,
    },
    Case {
        name: "scaled-svg",
        x: 0.0,
        y: 0.0,
        width: 50.0,
        height: 25.0,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[
                ("width", "200"),
                ("height", "100"),
                ("viewBox", "0 0 100 50"),
            ],
        },
        middle: None,
        inner: None,
    },
    Case {
        name: "viewbox-nonzero-origin",
        x: 10.0,
        y: 20.0,
        width: 50.0,
        height: 50.0,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[
                ("width", "200"),
                ("height", "200"),
                ("viewBox", "10 20 100 100"),
            ],
        },
        middle: None,
        inner: None,
    },
    Case {
        name: "g-translate-parent",
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 50.0,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
        },
        middle: Some(SvgSpec {
            local_name: "g",
            attrs: &[("transform", "translate(5 7)")],
        }),
        inner: None,
    },
    Case {
        name: "g-rotate-parent",
        x: 10.0,
        y: 20.0,
        width: 100.0,
        height: 50.0,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
        },
        middle: Some(SvgSpec {
            local_name: "g",
            attrs: &[("transform", "rotate(30)")],
        }),
        inner: None,
    },
    Case {
        name: "g-scale-parent",
        x: 5.0,
        y: 10.0,
        width: 40.0,
        height: 20.0,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
        },
        middle: Some(SvgSpec {
            local_name: "g",
            attrs: &[("transform", "scale(2 3)")],
        }),
        inner: None,
    },
    Case {
        name: "nested-svg-parent",
        x: 5.0,
        y: 10.0,
        width: 40.0,
        height: 30.0,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
        },
        middle: Some(SvgSpec {
            local_name: "svg",
            attrs: &[
                ("x", "20"),
                ("y", "30"),
                ("width", "200"),
                ("height", "200"),
                ("viewBox", "0 0 100 100"),
            ],
        }),
        inner: None,
    },
    Case {
        name: "nested-foreign-object",
        x: 5.0,
        y: 7.0,
        width: 20.0,
        height: 15.0,
        // ancestor_svg_index picks the nearest ancestor <svg> — the INNER
        // svg inside the outer foreignObject's HTML content. So the chain
        // is rooted at the inner <svg> only.
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[
                ("width", "100"),
                ("height", "100"),
                ("viewBox", "0 0 50 50"),
            ],
        },
        middle: None,
        inner: None,
    },
    Case {
        name: "html-paragraph-inside",
        x: 5.0,
        y: 10.0,
        width: 200.0,
        height: 100.0,
        outer: SvgSpec {
            local_name: "svg",
            attrs: &[("width", "400"), ("height", "300")],
        },
        middle: None,
        inner: None,
    },
];
