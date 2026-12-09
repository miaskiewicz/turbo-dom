use super::same_parsed_value;

#[test]
fn css_value_equality_preserves_float_precision_and_rejects_unparsed_values() {
    assert!(same_parsed_value("width", "010px", "10px"));
    assert!(same_parsed_value("width", "+10px", "10px"));
    assert!(same_parsed_value("width", "1.00000001px", "1px"));
    assert!(!same_parsed_value("width", "1.0000001px", "1px"));
    assert!(!same_parsed_value("width", "bogus", "bogus"));
    assert!(!same_parsed_value("width", "!", "1px"));
    assert!(!same_parsed_value("width", "1px", "!"));
}
