use super::*;

#[test]
fn overflowing_coordinates_keep_only_a_finite_valid_prefix() {
    for source in [
        "M0 0 L1e300 0",
        "M0 0 A10 10 0 0 1 1e300 0",
        "M0 0 A1e300 10 0 0 1 10 0",
        "M0 0 A10 10 1e300 0 1 10 0",
        "M1e300 0 L10 0",
    ] {
        let path = parse(source);
        assert!(path.is_finite(), "{source}");
        assert_eq!(path.perimeter(1e-6), 0.0, "{source}");
    }
}

#[test]
fn repeated_close_commands_do_not_recurse_on_the_native_stack() {
    let path = parse(&format!("M0 0 L10 0 {}", "Z ".repeat(100_000)));
    assert_eq!(path.perimeter(1e-6), 20.0);
    assert!(path.is_finite());
}

fn stroke_query(dashes: &str) -> Query<'_> {
    Query {
        is_path: false,
        oval: None,
        is_rounded: false,
        op: 3,
        x: 5.0,
        y: 0.0,
        width: 2.0,
        evenodd: false,
        cap: "butt",
        join: "miter",
        miter: 4.0,
        dashes,
        offset: 0.0,
        path_length: -1.0,
    }
}

#[test]
fn group_path_bounds_distinguish_empty_moves_and_segments() {
    let mut query = stroke_query("");
    query.op = 5;
    assert_eq!(measure("", query), [0.0, 0.0, 0.0, 0.0, 0.0]);
    let mut query = stroke_query("");
    query.op = 5;
    assert_eq!(measure("Z", query), [0.0, 0.0, 0.0, 0.0, 0.0]);
    let mut query = stroke_query("");
    query.op = 5;
    assert_eq!(
        measure(&format!("M1 2 {}", "Z ".repeat(100_000)), query),
        [1.0, 2.0, 0.0, 0.0, 1.0]
    );
    let mut query = stroke_query("");
    query.op = 5;
    assert_eq!(
        measure("M100 100 M200 200", query),
        [200.0, 200.0, 0.0, 0.0, 1.0]
    );
    let mut query = stroke_query("");
    query.op = 5;
    assert_eq!(
        measure("M1 2 Z M100 200", query),
        [1.0, 2.0, 99.0, 198.0, 1.0]
    );
    let mut query = stroke_query("");
    query.op = 5;
    assert_eq!(
        measure("M1 2 L2 2 M100 200 Z M300 400", query),
        [1.0, 2.0, 99.0, 198.0, 1.0]
    );
    let mut query = stroke_query("");
    query.op = 5;
    assert_eq!(
        measure("M100 100 L110 100 M200 200", query),
        [100.0, 100.0, 10.0, 0.0, 1.0]
    );
    let mut query = stroke_query("");
    query.op = 5;
    assert_eq!(measure(&" ".repeat(1_000_001), query), [-1.0]);
}

#[test]
fn dash_queries_bound_work_and_reject_invalid_patterns() {
    assert_eq!(measure("M0 0 H10", stroke_query("1e-10 1e-10")), [-1.0]);
    for dashes in ["-1 2", "1e300 2", "0 0", "1e-300 1e-300"] {
        assert_eq!(measure("M0 0 H10", stroke_query(dashes)), [1.0], "{dashes}");
    }
    assert_eq!(measure("M0 0 H10", stroke_query("3")), [0.0]);
    assert_eq!(measure(&" ".repeat(1_000_001), stroke_query("")), [-1.0]);
}

#[test]
fn path_length_calibration_keeps_dash_work_bounded() {
    let mut query = stroke_query("1 1");
    query.path_length = 1e15;
    assert_eq!(measure("M0 0 H10", query), [-1.0]);
    let mut query = stroke_query("1 1");
    query.path_length = 1e-40;
    assert_eq!(measure("M0 0 H10", query), [-1.0]);
    let mut query = stroke_query("1 1");
    query.path_length = 1e-320;
    assert_eq!(measure("M0 0 H10", query), [-1.0]);
    let mut query = stroke_query("1 1");
    query.path_length = 1.0;
    query.offset = f64::from(f32::MAX);
    assert_eq!(measure("M0 0 H10", query), [-1.0]);
    let mut query = stroke_query("1 1");
    query.path_length = 1.0;
    assert_eq!(measure("M0 0 H0", query), [0.0]);
    let mut query = stroke_query("1 1");
    query.path_length = 0.0;
    assert_eq!(measure("M0 0 H10", query), [1.0]);
}

#[test]
fn css_path_decodes_css_strings_and_rejects_non_path_values() {
    assert_eq!(css_path("path(\"M0 0 H50\")").as_deref(), Some("M0 0 H50"));
    assert_eq!(
        css_path(r#"PATH('M0 0 H\35 0')"#).as_deref(),
        Some("M0 0 H50")
    );
    for value in [
        "none",
        "initial",
        "path()",
        "path(42)",
        "path('M0 0') extra",
        "path('a' 'b')",
    ] {
        assert_eq!(css_path(value), None, "{value}");
    }
}

#[test]
fn cubic_length_admission_and_work_are_bounded() {
    let good = "M0 0 C0 100 100 100 100 0";
    assert!(certified_path_curves(good, &parse(good), false));
    assert!(normalize_path_numbers("M0 0 C1e-2 0 1 1 2 0").is_some());
    assert!(normalize_path_numbers("M0 0 C1e-1000 0 1 1 2 0").is_none());
    for input in [
        "M0 0 C1e 0 1 1 2 0",
        "M0 0 C1e- 0 1 1 2 0",
        "M0 0 C1. 0 1 1 2 0",
    ] {
        assert!(normalize_path_numbers(input).is_none());
    }
    assert!(normalize_path_numbers(&"0".repeat(1_000_001)).is_none());
    assert!(normalize_path_numbers(&"1e-40 ".repeat(60_000)).is_none());
    assert!(normalize_path_numbers("M0 0 A50 50 0 01100 0").is_some());
    let relative = "m0 0 c0 100 100 100 100 0 s100 -100 100 0";
    assert!(certified_path_curves(relative, &parse(relative), false));
    let quadratic = normalize_path_numbers("M0 0 Q1 1 2 0").unwrap();
    let normalized = parse_with_float_inputs(&quadratic, true).unwrap();
    assert!(certified_path_curves(&quadratic, &normalized, false));
    for input in ["M0 0 C0 100001 1 1 2 0"] {
        assert!(!certified_path_curves(input, &parse(input), false));
    }
    let mut source = String::from("M0 0");
    for _ in 0..2000 {
        source.push_str(" C0 100 100 100 100 0");
    }
    assert!(source.len() < 1_000_000);
    assert!(cubic_path_length(&parse(&source)).is_none());
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn arc_query_count_is_bounded_before_decomposition() {
    let mut source = String::from("M0 0");
    for _ in 0..4097 {
        source.push_str(" A1 1 0 0 1 1 0");
    }
    let mut query = stroke_query("");
    query.op = 0;
    query.is_path = true;
    assert_eq!(measure(&source, query), vec![-1.0]);
}

#[test]
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn arc_query_uses_prior_measurement_on_unverified_platforms() {
    let source = "M0 0 A50 50 0 0 1 100 0";
    let mut query = stroke_query("");
    query.op = 0;
    query.is_path = true;
    assert_eq!(measure(source, query), vec![parse(source).perimeter(1e-6)]);
}

#[test]
fn float_curve_bounds_reject_multiple_contours() {
    let one = parse("M0 0 Q50 100 100 0");
    let bounds = float_curve_bounds(&one).unwrap();
    assert_eq!(
        (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
        (0.0, 0.0, 100.0, 50.0)
    );
    let trailing = float_curve_bounds(&parse("M0 0 Q50 100 100 0 M200 200")).unwrap();
    assert_eq!(
        (trailing.x0, trailing.y0, trailing.x1, trailing.y1),
        (0.0, 0.0, 200.0, 200.0)
    );
    let two = parse("M0 0 Q50 100 100 0 M200 200 Q250 300 300 200");
    let bounds = float_curve_bounds(&two).unwrap();
    assert_eq!(
        (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
        (0.0, 0.0, 300.0, 250.0)
    );
    assert!(float_curve_bounds(&parse("M0 0")).is_none());
    assert_eq!(enclosing_extent(-1.0, 1.0), 2.0);
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn conic_bounds_admission_and_work_are_bounded() {
    assert!(arc_box([0.0, 0.0], [20.0, 10.0], 10.0, 8.0, 30.0, false, true).is_some());
    for (start, end, rx, ry, angle) in [
        ([0.0, 0.0], [0.00001, 0.0], 1.0, 1.0, 0.0),
        ([0.0, 0.0], [20.0, 10.0], 0.000001, 1.0, 0.0),
        ([0.0, 0.0], [20.0, 10.0], 1.0, 102.0, 0.0),
        ([0.0, 0.0], [20.0, 10.0], 1.0, 1.0, 721.0),
        ([0.0, 0.0], [101.0, 10.0], 1.0, 1.0, 0.0),
        ([0.0, 0.0], [f32::NAN, 1.0], 1.0, 1.0, 0.0),
    ] {
        assert!(arc_box(start, end, rx, ry, angle, false, true).is_none());
    }
    let source = format!("M0 0 {}", "A1 1 0 0 1 1 0 ".repeat(4097));
    for op in [4, 5] {
        let mut query = stroke_query("");
        query.is_path = true;
        query.op = op;
        assert_eq!(measure(&source, query), [-1.0]);
    }
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn oval_measure_profile_rejects_unproven_inputs() {
    assert!(oval_measure([0.0, 0.0, 10.0, 5.0], 3.0).is_some());
    for input in [
        [0.0, 0.0, 0.0, 5.0],
        [0.0, 0.0, 10.0, -1.0],
        [0.0, 0.0, 101.0, 5.0],
        [100.0, 0.0, 1.0, 1.0],
        [0.0, f64::NAN, 1.0, 1.0],
        [0.0, 0.0, 0.000001, 1.0],
    ] {
        assert!(oval_measure(input, 3.0).is_none(), "{input:?}");
    }
    assert!(oval_measure([0.0, 0.0, 10.0, 5.0], f64::NAN).is_none());
}

#[test]
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn oval_measure_declines_unverified_platforms() {
    assert!(oval_measure([0.0, 0.0, 10.0, 5.0], 3.0).is_none());
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn rounded_measure_profile_rejects_unproven_inputs() {
    let good = "M2 0H18A2 1 0 0 1 20 1V11A2 1 0 0 1 18 12H2A2 1 0 0 1 0 11V1A2 1 0 0 1 2 0Z";
    assert!(rounded_rect_measure(good, 3.0).is_some());
    for input in [
        "M2 0H18A2 1 0 0 1 20 1V11A2 1 0 0 1 18 12H2A2 1 0 0 1 0 11V1A2 1 0 0 1 2 0",
        "M2 0H18A2 1 0 0 1 20 1V11A3 1 0 0 1 18 12H2A2 1 0 0 1 0 11V1A2 1 0 0 1 2 0Z",
        "M2 0H18A2 1 0 0 1 20 1V11A2 1 0 0 1 18 12H2A2 1 0 0 1 0 11V1A2 1 0 0 1 3 0Z",
        "M2.001 0H18A2 1 0 0 1 20 1V11A2 1 0 0 1 18 12H2A2 1 0 0 1 0 11V1A2 1 0 0 1 2.001 0Z",
    ] {
        assert!(rounded_rect_measure(input, 3.0).is_none(), "{input}");
    }
    assert!(rounded_rect_measure(good, f64::NAN).is_none());
    assert!(conic_path_measure(&[], 0.0).is_none());
}

#[test]
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn rounded_measure_declines_unverified_platforms() {
    assert!(rounded_rect_measure(
        "M2 0H18A2 1 0 0 1 20 1V11A2 1 0 0 1 18 12H2A2 1 0 0 1 0 11V1A2 1 0 0 1 2 0Z",
        3.0
    )
    .is_none());
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn rounded_measure_requires_the_complete_absolute_command_profile() {
    let commands = [
        "M2 0",
        "H18",
        "A2 1 0 0 1 20 1",
        "V11",
        "A2 1 0 0 1 18 12",
        "H2",
        "A2 1 0 0 1 0 11",
        "V1",
        "A2 1 0 0 1 2 0",
        "Z",
    ];
    let replacements = [
        "m2 0", "L18 0", "L20 1", "L20 11", "L18 12", "L2 12", "L0 11", "L0 1", "L2 0", "L2 0",
    ];
    assert!(rounded_rect_measure(&commands.join(" "), 3.0).is_some());
    for (index, replacement) in replacements.into_iter().enumerate() {
        let mut changed = commands;
        changed[index] = replacement;
        let source = changed.join(" ");
        assert!(svgtypes::PathParser::from(source.as_str()).all(|segment| segment.is_ok()));
        assert!(
            rounded_rect_measure(&source, 3.0).is_none(),
            "command {index}: {source}"
        );
    }
    let extra_contour = format!("{} M0 0", commands.join(" "));
    assert!(rounded_rect_measure(&extra_contour, 3.0).is_none());
}

#[test]
fn normalized_path_output_budget_covers_separators_flags_and_numbers() {
    let base = format!("M0 0 {}", "L1e-40 1e-40 ".repeat(20_000));
    let base_output = normalize_path_numbers(&base).unwrap();
    assert!(base_output.len() < 2_000_000);
    // All sources remain below the input budget and have valid SVG grammar.
    let boundary = format!("{base}{}", " ".repeat(2_000_000 - base_output.len()));
    assert!(boundary.len() < 1_000_000);
    assert_eq!(normalize_path_numbers(&boundary).unwrap().len(), 2_000_000);
    assert!(normalize_path_numbers(&format!("{boundary}Z")).is_none());
    let number = format!("{base}{}L1 1", " ".repeat(1_999_999 - base_output.len()));
    let flags = format!(
        "{base}{}A1 1 0 0 1 1 1",
        " ".repeat(1_999_989 - base_output.len())
    );
    for source in [number, flags] {
        assert!(source.len() < 1_000_000);
        assert!(svgtypes::PathParser::from(source.as_str()).all(|segment| segment.is_ok()));
        assert!(normalize_path_numbers(&source).is_none());
    }
    assert!(normalize_path_numbers("M0 0 L100000 0").is_some());
    for source in ["M0 0 L100001 0", "M0 0 L1e6 0", "M0 0 A1 1 0 2 1 1 1"] {
        assert!(normalize_path_numbers(source).is_none(), "{source}");
    }
}

#[test]
fn certified_cubic_bbox_query_uses_the_float_curve_extrema() {
    let mut query = stroke_query("");
    query.is_path = true;
    query.op = 4;
    assert_eq!(
        measure("M0 0 C0 100 100 100 100 0", query),
        [0.0, 0.0, 100.0, 75.0]
    );
    // Invalid authored starts are rejected by the SVG parser before box math.
    let missing_move = parse("L10 20");
    assert!(missing_move.elements().is_empty());
    assert!(float_curve_bounds(&missing_move).is_none());
    let mut quadratic = BezPath::new();
    quadratic.move_to((0.0, 0.0));
    quadratic.quad_to((5.0, 10.0), (10.0, 0.0));
    // The cubic walker rejects an unconverted quadratic; the public parser has
    // a separate conversion for the certified cubic measurement path.
    assert!(cubic_path_walk(&quadratic, None).is_none());
    assert!(
        cubic_path_length(&parse_with_float_inputs("M0 0 Q5 10 10 0", true).unwrap()).is_some()
    );
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn float_arc_measurement_keeps_degenerate_and_extreme_input_finite() {
    let origin = Point::new(0.0, 0.0);
    for (start, end, rx, ry) in [
        (origin, Point::new(10.0, 0.0), 0.0, 1.0),
        (origin, Point::new(10.0, 0.0), 1.0, 0.0),
        (origin, origin, 1.0, 1.0),
    ] {
        assert!(measurement_arc(start, end, rx, ry, 0.0, false, true)
            .unwrap()
            .is_empty());
    }
    let curves =
        measurement_arc(origin, Point::new(100.0, 0.0), 50.0, 50.0, 0.0, false, true).unwrap();
    assert!(!curves.is_empty());
    assert!(curves.iter().flatten().all(|point| point.is_finite()));
    let end = curves.last().unwrap()[2];
    assert!((end.x - 100.0).abs() < 0.001 && end.y.abs() < 0.001);
    for source in [
        "M0 0 A1e40 1 0 0 1 1 0",
        "M1 0 A3e38 3e38 0 0 1 1.0000001 0",
    ] {
        let path = parse_with_float_inputs(source, true).unwrap();
        assert!(path.is_finite(), "{source}");
        assert_eq!(path.perimeter(1e-6), 0.0, "{source}");
    }
}

fn with_svg_native_bindings(test: impl FnOnce(&mut v8::PinScope)) {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><svg><rect id='rect'/></svg></body>",
    );
    let global = context.global(scope);
    bind_method(scope, global, "__probeSvgTransform", transform_matrix);
    bind_method(scope, global, "__probeSvgViewport", viewport_provider);
    bind_method(scope, global, "__probeSvgScreen", screen_ctm_provider);
    bind_method(scope, global, "__probeSvgText", text_geometry_provider);
    test(scope);
    reset();
}

fn svg_native_json(scope: &mut v8::PinScope, source: &str) -> serde_json::Value {
    let source = v8::String::new(scope, &format!("JSON.stringify({source})")).unwrap();
    let result = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap()
}

#[test]
fn svg_transform_binding_bounds_work_and_handles_each_affine_component() {
    with_svg_native_bindings(|scope| {
        let values = svg_native_json(
            scope,
            r#"[
            __probeSvgTransform('translate(2 3)', false),
            __probeSvgTransform('scale(2 3)', false),
            __probeSvgTransform('rotate(90)', false),
            __probeSvgTransform('skewX(45)', false),
            __probeSvgTransform('skewY(45)', false)
        ]"#,
        );
        for (index, expected) in [
            [1.0, 0.0, 0.0, 1.0, 2.0, 3.0],
            [2.0, 0.0, 0.0, 3.0, 0.0, 0.0],
            [0.0, 1.0, -1.0, 0.0, 0.0, 0.0],
            [1.0, 0.0, 1.0, 1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0, 1.0, 0.0, 0.0],
        ]
        .into_iter()
        .enumerate()
        {
            for (actual, expected) in values[index].as_array().unwrap().iter().zip(expected) {
                assert!((actual.as_f64().unwrap() - expected).abs() < 1e-12);
            }
        }
        assert_eq!(
            svg_native_json(
                scope,
                r#"(() => {
            const rejected = [null, {}, ' '.repeat(1000001), 'é'.repeat(500001), 'translate(0 0) '.repeat(4097)];
            return rejected.every(value => __probeSvgTransform(value, false) === undefined);
        })()"#
            ),
            true
        );
        assert_eq!(
            svg_native_json(
                scope,
                r#"__probeSvgTransform('translate(0 0) '.repeat(4096), false)"#
            ),
            serde_json::json!([1, 0, 0, 1, 0, 0])
        );
    });
}

#[test]
fn svg_provider_binding_validates_real_window_owners_and_reads_data_descriptors() {
    with_svg_native_bindings(|scope| {
        assert_eq!(
            svg_native_json(
                scope,
                r#"(() => {
            const detached = document.implementation.createHTMLDocument('detached').documentElement;
            return [__probeSvgViewport, __probeSvgScreen, __probeSvgText].every(fn =>
                fn(null) === undefined && fn({}) === undefined && fn(detached) === undefined);
        })()"#
            ),
            true
        );
        crate::browser_env::run_engine_script(scope, r#"
            globalThis.svgProviderReads = 0;
            globalThis.svgHostProvider = () => { svgProviderReads++; return []; };
            for (const name of ['layoutUsedSize', 'layoutSVGScreenCTM', 'layoutSVGTextQuery']) {
                Object.defineProperty(__tsNs, name, {value:svgHostProvider,writable:true,configurable:true});
            }
        "#).unwrap();
        assert_eq!(
            svg_native_json(
                scope,
                r#"[
            __probeSvgViewport(document.getElementById('rect')) === svgHostProvider,
            __probeSvgScreen(document.getElementById('rect')) === svgHostProvider,
            __probeSvgText(document.getElementById('rect')) === svgHostProvider,
            svgProviderReads
        ]"#
            ),
            serde_json::json!([true, true, true, 0])
        );
        crate::browser_env::run_engine_script(scope, r#"
            for (const name of ['layoutUsedSize', 'layoutSVGScreenCTM', 'layoutSVGTextQuery']) {
                Object.defineProperty(__tsNs, name, {get(){svgProviderReads++;return svgHostProvider},configurable:true});
            }
        "#).unwrap();
        assert_eq!(
            svg_native_json(
                scope,
                r#"[
            __probeSvgViewport(document.getElementById('rect')) === undefined,
            __probeSvgScreen(document.getElementById('rect')) === undefined,
            __probeSvgText(document.getElementById('rect')) === undefined,
            svgProviderReads
        ]"#
            ),
            serde_json::json!([true, true, true, 0])
        );
    });
}

#[test]
fn authored_svg_numeric_syntax_keeps_the_valid_prefix_bounded() {
    for (source, expected) in [
        ("M0 0 L10. 0", 10.0),
        ("M0 0 L10 0 A1 1 0 2 0 20 0", 10.0),
        ("M0 0 L10 0 L1e101 0", 10.0),
        ("M0 0 L10 0 L1e-101 0", 20.0),
        ("M0 0 L10 0 Q. 0 20 0", 10.0),
    ] {
        let path = parse(source);
        assert!(path.is_finite(), "{source}");
        assert!((path.perimeter(1e-6) - expected).abs() < 1e-6, "{source}");
        assert!(normalize_path_numbers(source).is_none(), "{source}");
    }
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn authored_svg_extreme_arcs_never_publish_nonfinite_curves() {
    for radius in ["1e-30", "1e-20", "1e-10", "1", "1e10", "1e20", "3e38"] {
        for endpoint in ["1e-20", "0.001", "1", "100", "1e10", "1e20", "3e38"] {
            for large in [0, 1] {
                let source = format!("M0 0 A{radius} {radius} 45 {large} 1 {endpoint} 0");
                // Valid authored syntax can exceed the certified f32 arithmetic domain.
                assert!(svgtypes::PathParser::from(source.as_str()).all(|part| part.is_ok()));
                if let Some(path) = parse_with_float_inputs(&source, true) {
                    assert!(path.is_finite(), "{source}");
                    assert!(path.perimeter(1e-6).is_finite(), "{source}");
                }
            }
        }
    }
}

#[test]
fn public_svg_degenerate_arc_retains_its_move_point() {
    with_svg_native_bindings(|scope| {
        assert_eq!(
            svg_native_json(
                scope,
                r#"(() => {
              const path=document.createElementNS('http://www.w3.org/2000/svg','path');
              document.querySelector('svg').append(path);
              path.setAttribute('d','M0 0 A1 1 0 0 1 0 0');
              const point=path.getPointAtLength(0);
              return [path.getTotalLength(),point.x,point.y];
            })()"#
            ),
            serde_json::json!([0, 0, 0])
        );
    });
}

#[test]
fn canvas_guard_svg_provider_lookup_propagates_host_failure_then_recovers() {
    with_svg_native_bindings(|scope| {
        let global = scope.get_current_context().global(scope);
        let installed = crate_surface::engine_namespace(scope).unwrap();
        let unavailable = crate_surface::run_engine_script(
            scope,
            r#"
            globalThis.svgRect=document.getElementById('rect');
            globalThis.lookup=()=>[__probeSvgViewport,__probeSvgScreen,__probeSvgText].map(fn=>{
                try{return typeof fn(svgRect)} catch(error){return error}
            });
            return new Proxy({}, {getOwnPropertyDescriptor(_,key){throw key}});
        "#,
        )
        .unwrap()
        .to_object(scope)
        .unwrap();
        crate_surface::share_engine_namespace(scope, global, unavailable);
        assert_eq!(
            svg_native_json(scope, "lookup()"),
            serde_json::json!(["layoutUsedSize", "layoutSVGScreenCTM", "layoutSVGTextQuery"])
        );
        crate_surface::share_engine_namespace(scope, global, installed);
        assert_eq!(
            svg_native_json(scope, "lookup()"),
            serde_json::json!(["undefined", "undefined", "undefined"])
        );
        crate_surface::run_engine_script(
            scope,
            r#"
            __tsNs.layoutUsedSize=__tsNs.layoutSVGScreenCTM=__tsNs.layoutSVGTextQuery=()=>[];
        "#,
        )
        .unwrap();
        assert_eq!(
            svg_native_json(scope, "lookup()"),
            serde_json::json!(["function", "function", "function"])
        );
    });
}

// Model the embedder watchdog interrupting the lookup on its way into V8.
#[test]
fn canvas_guard_svg_provider_lookup_preserves_watchdog_termination() {
    fn interrupted<'s>(
        scope: &mut v8::PinScope<'s, '_>,
        args: v8::FunctionCallbackArguments<'s>,
        rv: v8::ReturnValue<'s>,
    ) {
        let callback = v8::Local::<v8::Function>::try_from(args.get(1)).unwrap();
        let operation = args.get(2).int32_value(scope).unwrap();
        let receiver = v8::undefined(scope);
        scope.terminate_execution();
        assert!(callback.call(scope, receiver.into(), &[]).is_none());
        assert!(scope.is_execution_terminating());
        match operation {
            0 => viewport_provider(scope, args, rv),
            1 => screen_ctm_provider(scope, args, rv),
            _ => text_geometry_provider(scope, args, rv),
        }
    }

    with_svg_native_bindings(|scope| {
        let global = scope.get_current_context().global(scope);
        bind_method(scope, global, "__probeSvgInterrupted", interrupted);
        crate_surface::run_engine_script(
            scope,
            r#"
            globalThis.ran=0;
            globalThis.svgRect=document.getElementById('rect');
            __tsNs.layoutUsedSize=__tsNs.layoutSVGScreenCTM=__tsNs.layoutSVGTextQuery=()=>[];
        "#,
        )
        .unwrap();
        for operation in 0..3 {
            v8::tc_scope!(let scope,scope);
            let code = v8::String::new(
                scope,
                &format!("__probeSvgInterrupted(svgRect,()=>ran++,{operation});ran++"),
            )
            .unwrap();
            let script = v8::Script::compile(scope, code, None).unwrap();
            assert!(script.run(scope).is_none());
            assert!(scope.has_terminated());
            scope.cancel_terminate_execution();
            scope.reset();
        }
        assert_eq!(
            svg_native_json(
                scope,
                r#"[ran,typeof __probeSvgViewport(svgRect),typeof __probeSvgScreen(svgRect),typeof __probeSvgText(svgRect)]"#
            ),
            serde_json::json!([0, "function", "function", "function"])
        );
    });
}

#[test]
fn canvas_guard_svg_over_budget_cubic_query_never_returns_a_partial_point() {
    let source = format!("M0 0 {}", "C0 100 100 100 100 0 ".repeat(2000));
    let mut query = stroke_query("");
    query.op = 1;
    query.is_path = true;
    query.x = 0.0;
    assert_eq!(measure(&source, query), [-1.0]);
    let mut query = stroke_query("");
    query.op = 1;
    query.is_path = true;
    query.x = 0.0;
    assert_eq!(measure("M0 0 C0 100 100 100 100 0", query), [0.0, 0.0]);
}

#[test]
fn canvas_guard_svg_overflowing_conic_and_arc_do_not_return_invalid_coordinates() {
    // All coordinates are finite. The control point overflows the intermediate
    // weighted terms, which would otherwise let a NaN enter the length table.
    let segment = ([0.0, 0.0], [f32::MAX, 0.0], [1.0, 1.0], true);
    assert!(conic_path_measure(&[segment], 0.5).is_none());
    let control = ([0.0, 0.0], [1.0, 0.0], [1.0, 1.0], true);
    let (length, point) = conic_path_measure(&[control], 0.5).unwrap();
    assert!(length > 1.0 && point.iter().all(|v| v.is_finite()));

    // A very wide, large arc crosses beyond the finite f32 coordinate range.
    assert!(measurement_arc(
        Point::ZERO,
        Point::new(0.0, 1.0),
        f32::MAX,
        1.0,
        0.0,
        true,
        true
    )
    .is_none());
    // At the largest supported radius the angle still has to be resolvable.
    assert!(arc_box([0.0; 2], [0.001, 0.0], 101.0, 101.0, 0.0, false, true).is_none());
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        assert!(arc_box([0.0; 2], [0.01, 0.0], 101.0, 101.0, 0.0, false, true).is_some());
    }
}

#[test]
fn cubic_backtrack_keeps_pinned_angle_rounding_at_both_scales() {
    // Rows 13 and 43 of the independently captured Chrome 158 control.
    let source = "M16 -87 C116 -55 117 -103 -119 33";
    for scale in [1.0, 1.0 / 64.0] {
        let path: BezPath = parse(source)
            .iter()
            .map(|element| match element {
                PathEl::MoveTo(p) => PathEl::MoveTo(Point::new(p.x * scale, p.y * scale)),
                PathEl::CurveTo(a, b, c) => PathEl::CurveTo(
                    Point::new(a.x * scale, a.y * scale),
                    Point::new(b.x * scale, b.y * scale),
                    Point::new(c.x * scale, c.y * scale),
                ),
                _ => unreachable!(),
            })
            .collect();
        let length = cubic_path_length(&path).unwrap();
        assert_eq!(f64::from(length), 290.6336975097656 * scale);
        let target = (f64::from(length) * 0.75) as f32;
        let actual = cubic_path_walk(&path, Some(target)).unwrap().1.unwrap();
        assert_eq!(f64::from(actual[0]), -55.52593231201172 * scale);
        assert_eq!(f64::from(actual[1]), -2.3537988662719727 * scale);
        // A one-ULP angle error must remain visible; no geometry tolerance.
        assert_ne!(f64::from(actual[1]), -2.3537983894348145 * scale);
    }
}

#[test]
fn portable_conic_line_measurement_clamps_distance_to_its_endpoints() {
    let segment = ([0., 0.], [0., 0.], [10., 0.], false);
    for (distance, expected) in [(-1., [0., 0.]), (5., [5., 0.]), (20., [10., 0.])] {
        let (length, point) = conic_path_measure(&[segment], distance).unwrap();
        assert_eq!(length, 10.);
        assert_eq!(point, expected);
    }
}

#[test]
fn portable_conic_subdivision_keeps_quarter_curve_endpoints_and_finite_length() {
    let segment = ([100., 0.], [100., 100.], [0., 100.], true);
    let (length, start) = conic_path_measure(&[segment], 0.).unwrap();
    let (_, end) = conic_path_measure(&[segment], 1000.).unwrap();
    assert!((150. ..160.).contains(&length));
    assert_eq!(start, [100., 0.]);
    assert_eq!(end, [0., 100.]);
}

#[test]
fn portable_curve_source_admission_checks_arc_controls_and_quadratic_mode() {
    let arc = "M0 0 A10 10 0 0 1 10 10 Z";
    assert!(certified_path_curves(arc, &parse(arc), true));
    assert!(!certified_path_curves(
        "M0 0 A100001 10 0 0 1 10 10",
        &parse(arc),
        true
    ));
    let quadratic = "M0 0 Q10 20 30 0";
    let path = parse_with_float_mode(quadratic, true, false).unwrap();
    assert!(certified_path_curves(quadratic, &path, true));
    assert!(!certified_path_curves(quadratic, &path, false));
}

#[test]
fn portable_curve_bounds_require_move_and_match_sidecars_by_element_index() {
    let mut invalid = parse("M0 0 L1 2");
    // The safe mutable element API can remove the initial move contract.
    invalid.elements_mut()[0] = PathEl::LineTo(Point::new(1., 2.));
    assert!(float_curve_bounds_with_arcs(&invalid, &[]).is_none());
    let path = parse("M0 0 L10 0");
    let rect = kurbo::Rect::new(-2., -3., 20., 30.);
    assert_eq!(
        float_curve_bounds_with_arcs(&path, &[(1, rect)]),
        Some(rect)
    );
    assert_eq!(
        float_curve_bounds_with_arcs(&path, &[(2, rect)]),
        Some(kurbo::Rect::new(0., 0., 10., 0.))
    );
}

#[test]
fn portable_zero_radius_float_arc_remains_a_line() {
    let path = parse_with_float_inputs("M3 4 A0 10 0 0 1 5 6", true).unwrap();
    assert_eq!(
        path.elements(),
        &[
            PathEl::MoveTo(Point::new(3., 4.)),
            PathEl::LineTo(Point::new(5., 6.))
        ]
    );
}

#[test]
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn unverified_float_arc_modes_decline_without_publishing_partial_bounds() {
    let source = "M0 0 A10 10 0 0 1 10 10";
    assert!(
        measurement_arc(Point::ZERO, Point::new(10., 10.), 10., 10., 0., false, true).is_none()
    );
    assert!(arc_box([0., 0.], [10., 10.], 10., 10., 0., false, true).is_none());
    assert!(parse_with_float_inputs(source, true).is_none());
    let mut bounds = Vec::new();
    assert!(parse_with_arc_bounds(source, true, true, Some(&mut bounds)).is_none());
    assert!(bounds.is_empty());
}

#[test]
fn platform_numeric_implementation_matches_existing_qualification() {
    let qualified = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    assert_eq!(
        measurement_arc(Point::ZERO, Point::new(20., 10.), 10., 8., 30., false, true).is_some(),
        qualified
    );
    assert_eq!(
        arc_box([0., 0.], [20., 10.], 10., 8., 30., false, true).is_some(),
        qualified
    );
    assert_eq!(oval_measure([0., 0., 10., 5.], 3.).is_some(), qualified);
    assert_eq!(
        rounded_rect_measure(
            "M2 0 H8 A2 2 0 0 1 10 2 V8 A2 2 0 0 1 8 10 H2 A2 2 0 0 1 0 8 V2 A2 2 0 0 1 2 0 Z",
            3.
        )
        .is_some(),
        qualified
    );
}
