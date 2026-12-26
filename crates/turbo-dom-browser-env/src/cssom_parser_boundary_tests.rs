//! Parser boundary contracts before CSSOM mutation admission.
use super::*;

#[test]
fn malformed_if_tests_do_not_admit_partial_boolean_groups() {
    let open = TokenOrValue::Token(Token::ParenthesisBlock);
    let ident = TokenOrValue::Token(Token::Ident("unknown".into()));
    assert_eq!(if_test(&[&open]), None);
    assert_eq!(if_test(&[&ident]), None);
    assert!(!boolean_expression(&[&open]));
}

#[test]
fn rule_name_parsers_require_the_right_at_keyword_and_one_identifier() {
    assert_eq!(keyframe_prelude_name("@media spin"), None);
    assert_eq!(
        keyframe_prelude_name("@keyframes spin"),
        Some("spin".into())
    );
    assert_eq!(parse_counter_style_name("42"), None);
    assert_eq!(parse_counter_style_name("foo/**/"), None);
    assert_eq!(
        parse_counter_style_name("foo"),
        Some(("foo".into(), "foo".into()))
    );
    assert_eq!(parse_counter_style_prelude("@layer tally"), None);
    assert_eq!(typed_descriptor_rule("media", "screen", "x {}"), None);
}

#[test]
fn tree_counting_rewrite_preserves_unrelated_sibling_text() {
    assert_eq!(
        tree_counted("sibling-other() + sibling-index() + sibling-count(1)"),
        "sibling-other() + 1 + sibling-count(1)"
    );
    assert_eq!(tree_counted("sibling-index(  ) + sibling-count()"), "1 + 1");
    assert_eq!(tree_counted("sibling-index("), "sibling-index(");
}

#[test]
fn numeric_prefix_scanner_does_not_consume_an_incomplete_exponent() {
    assert_eq!(counter_numeric_literal("1e+"), Some(1.0));
    assert_eq!(counter_numeric_literal("-2E-"), Some(-2.0));
    assert_eq!(counter_numeric_literal("2e+3px"), Some(2000.0));
    assert_eq!(counter_numeric_literal("e3"), None);
}

#[test]
fn counter_math_rejects_exhausted_work_and_excess_depth_before_reading() {
    for (depth, remaining) in [(0, 0), (COUNTER_CALC_DEPTH + 1, 1)] {
        let mut source = ParserInput::new("1");
        let mut parser = Parser::new(&mut source);
        let start = parser.position();
        let mut budget = CounterCalcBudget {
            remaining,
            exceptional: false,
            serialization: None,
            unresolved: false,
            initial_font_size: None,
        };
        assert!(counter_calc_value(&mut parser, depth, &mut budget).is_err());
        assert_eq!(parser.position(), start);
        assert!(!budget.exceptional);
    }
    let mut source = ParserInput::new(" ");
    let mut parser = Parser::new(&mut source);
    let start = parser.position();
    let mut budget = CounterCalcBudget {
        remaining: 0,
        exceptional: false,
        serialization: None,
        unresolved: false,
        initial_font_size: None,
    };
    assert!(counter_math::whitespace(&mut parser, &mut budget).is_err());
    assert_eq!(parser.position(), start);
}

#[test]
fn counter_descriptors_reject_noninteger_and_nonsymbol_tokens() {
    let mut source = ParserInput::new("foo");
    let mut parser = Parser::new(&mut source);
    let mut work = COUNTER_DESCRIPTOR_WORK;
    assert_eq!(counter_integer(&mut parser, &mut work, None), None);
    assert_eq!(parse_counter_symbols(""), None);
    assert_eq!(parse_counter_descriptor("prefix", "1"), None);
    assert_eq!(parse_counter_descriptor("range", "1 \"x\""), None);
    assert_eq!(parse_counter_descriptor("range", "bogus"), None);
    assert_eq!(parse_counter_descriptor("range", "unknown 10"), None);
    assert_eq!(parse_counter_descriptor("range", "0 unknown"), None);
    assert_eq!(
        parse_counter_descriptor("range", "auto"),
        Some("auto".into())
    );
}

#[test]
fn descriptor_tokens_and_systems_reject_trailing_or_reserved_input() {
    assert_eq!(parse_counter_style_prelude("@counter-style decimal"), None);
    assert_eq!(
        parse_counter_style_prelude("@counter-style tally"),
        Some(("tally".into(), "tally".into()))
    );
    assert_eq!(parse_counter_system("cyclic extra"), None);
    assert_eq!(parse_counter_system("fixed 2 3"), None);
    assert_eq!(parse_counter_descriptor("prefix", "/"), None);
    assert_eq!(parse_counter_descriptor("pad", "2% a"), None);
    assert_eq!(counter_css_number(100000.0), "100000");
}

#[test]
fn counter_preflight_walks_every_nested_block_without_accepting_its_grammar() {
    for input in ["calc(1)", "(1)", "[1]", "{1}"] {
        let mut source = ParserInput::new(input);
        let mut parser = Parser::new(&mut source);
        let mut scan = CounterCalcScan {
            remaining: 8,
            max_depth: 0,
        };
        assert!(
            counter_calc_preflight(&mut parser, 0, &mut scan).is_ok(),
            "{input}"
        );
        assert_eq!(scan.remaining, 6, "one container and one number: {input}");
        assert_eq!(scan.max_depth, 1, "{input}");
        assert!(parser.is_exhausted());
    }
}

#[test]
fn keyframe_parser_rejects_bad_selector_and_recovers_at_next_block() {
    let mut source = ParserInput::new("bogus");
    let mut input = Parser::new(&mut source);
    let mut parser = CssParser {
        keyframes: true,
        ..Default::default()
    };
    assert!(QualifiedRuleParser::parse_prelude(&mut parser, &mut input).is_err());
    let mut source = ParserInput::new("from");
    let mut input = Parser::new(&mut source);
    assert_eq!(
        QualifiedRuleParser::parse_prelude(&mut parser, &mut input).unwrap(),
        "0%"
    );
}

#[test]
fn counter_comparisons_order_signed_zero_and_propagate_nan() {
    let cases: [(f64, f64, f64, f64); 12] = [
        (0.0, 0.0, 0.0, 0.0),
        (-0.0, 0.0, -0.0, 0.0),
        (0.0, -0.0, -0.0, 0.0),
        (-0.0, -0.0, -0.0, -0.0),
        (-2.0, 3.0, -2.0, 3.0),
        (3.0, -2.0, -2.0, 3.0),
        (2.0, 2.0, 2.0, 2.0),
        (0.0, 1.0, 0.0, 1.0),
        (1.0, 0.0, 0.0, 1.0),
        (-0.0, -1.0, -1.0, -0.0),
        (-1.0, -0.0, -1.0, -0.0),
        (
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
        ),
    ];
    for (left, right, min, max) in cases {
        assert_eq!(
            counter_calc_extreme(left, right, true).to_bits(),
            min.to_bits()
        );
        assert_eq!(
            counter_calc_extreme(left, right, false).to_bits(),
            max.to_bits()
        );
    }
    for (left, right) in [(f64::NAN, 1.0), (1.0, f64::NAN), (f64::NAN, f64::NAN)] {
        assert!(counter_calc_extreme(left, right, true).is_nan());
        assert!(counter_calc_extreme(left, right, false).is_nan());
    }
}

#[test]
fn counter_math_keeps_zero_sign_inside_min_max_and_clamp() {
    for (expression, negative) in [
        ("1 / min(-0,0)", true),
        ("1 / min(0,-0)", true),
        ("1 / max(-0,0)", false),
        ("1 / max(0,-0)", false),
        ("1 / min(-0,-0)", true),
        ("1 / max(-0,-0)", true),
        ("1 / clamp(-0,0,1)", false),
        ("1 / clamp(0,-0,1)", false),
        ("1 / clamp(-0,-0,0)", true),
        ("1 / clamp(-1,0,-0)", true),
    ] {
        let mut source = ParserInput::new(expression);
        let mut parser = Parser::new(&mut source);
        let mut budget = CounterCalcBudget {
            remaining: COUNTER_DESCRIPTOR_WORK,
            exceptional: false,
            serialization: None,
            unresolved: false,
            initial_font_size: None,
        };
        let value = counter_math::parse_sum(&mut parser, 0, &mut budget).unwrap();
        parser.expect_exhausted().unwrap();
        assert!(value.is_infinite(), "{expression}: {value}");
        assert_eq!(value.is_sign_negative(), negative, "{expression}");
        assert!(budget.exceptional, "{expression}");
    }
    for expression in [
        "min(NaN,1)",
        "max(1,NaN)",
        "clamp(NaN,0,1)",
        "clamp(0,NaN,1)",
        "clamp(0,1,NaN)",
    ] {
        let mut source = ParserInput::new(expression);
        let mut parser = Parser::new(&mut source);
        let mut budget = CounterCalcBudget {
            remaining: COUNTER_DESCRIPTOR_WORK,
            exceptional: false,
            serialization: None,
            unresolved: false,
            initial_font_size: None,
        };
        assert!(
            counter_math::parse_sum(&mut parser, 0, &mut budget)
                .unwrap()
                .is_nan(),
            "{expression}"
        );
        parser.expect_exhausted().unwrap();
    }
}
