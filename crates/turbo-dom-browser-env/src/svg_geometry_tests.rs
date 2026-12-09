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
    }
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
