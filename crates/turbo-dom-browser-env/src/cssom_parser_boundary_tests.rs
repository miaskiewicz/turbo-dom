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
    };
    assert!(counter_calc_whitespace(&mut parser, &mut budget).is_err());
    assert_eq!(parser.position(), start);
}

#[test]
fn counter_descriptors_reject_noninteger_and_nonsymbol_tokens() {
    let mut source = ParserInput::new("foo");
    let mut parser = Parser::new(&mut source);
    let mut work = COUNTER_DESCRIPTOR_WORK;
    assert_eq!(counter_integer(&mut parser, &mut work), None);
    assert_eq!(parse_counter_symbols(""), None);
    assert_eq!(parse_counter_descriptor("prefix", "1"), None);
    assert_eq!(parse_counter_descriptor("range", "1 \"x\""), None);
    assert_eq!(parse_counter_descriptor("range", "bogus"), None);
    assert_eq!(
        parse_counter_descriptor("range", "auto"),
        Some("auto".into())
    );
}
