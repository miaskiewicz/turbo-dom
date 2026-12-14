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
        is_oval: false,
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
    assert!(oval_measure("M10 0A10 5 0 0 1 -10 0A10 5 0 0 1 10 0Z", 3.0).is_some());
    for input in [
        "M10 0A10 5 0 0 1 -10 0A10 5 0 0 1 10 0",
        "M10 0A10 5 0 0 1 -10 0A10 6 0 0 1 10 0Z",
        "M101 0A101 5 0 0 1 -101 0A101 5 0 0 1 101 0Z",
        "M10.001 0A10.001 5 0 0 1 -10.001 0A10.001 5 0 0 1 10.001 0Z",
        "M0 0A0 5 0 0 1 0 0A0 5 0 0 1 0 0Z",
        "L10 0A10 5 0 0 1 -10 0A10 5 0 0 1 10 0Z",
        "M10 0L-10 0A10 5 0 0 1 10 0Z",
        "M10 0A10 5 0 0 1 -10 0L10 0Z",
        "M10 0A10 5 0 0 1 -10 0A10 5 0 0 1 10 0Z M0 0",
        "M10 0A10 0 0 0 1 -10 0A10 0 0 0 1 10 0Z",
        "M10 0A10 101 0 0 1 -10 0A10 101 0 0 1 10 0Z",
        "M10 0A10 5 0 0 1 -10 0A11 5 0 0 1 10 0Z",
        "M10 0A10 5 0 0 1 -10 1A10 5 0 0 1 10 0Z",
        "M10 0A10 5 0 0 1 -10 0A10 5 0 0 1 11 0Z",
        "M10 0A10 5 0 0 1 -10 0A10 5 0 0 1 10 1Z",
        "M10 101A10 5 0 0 1 -10 101A10 5 0 0 1 10 101Z",
        "M11 0A10 5 0 0 1 -10 0A10 5 0 0 1 11 0Z",
    ] {
        assert!(oval_measure(input, 3.0).is_none(), "{input}");
    }
    assert!(oval_measure("M10 0A10 5 0 0 1 -10 0A10 5 0 0 1 10 0Z", f64::NAN).is_none());
}

#[test]
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn oval_measure_declines_unverified_platforms() {
    assert!(oval_measure("M10 0A10 5 0 0 1 -10 0A10 5 0 0 1 10 0Z", 3.0).is_none());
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
