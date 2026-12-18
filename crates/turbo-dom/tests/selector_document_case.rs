use turbo_dom::Tree;

#[test]
fn document_mode_controls_type_selector_case_and_invalidates_query_cache() {
    let mut tree = Tree::parse("<div id=target></div>");
    let target = tree.query_selector("#target").unwrap();
    assert_eq!(tree.query_selector("DIV"), Some(target));
    let units: Vec<_> = "DIV".encode_utf16().collect();
    assert_eq!(tree.query_selector_units(&units), Some(target));
    tree.set_html_document(false);
    assert_eq!(tree.query_selector("DIV"), None);
    assert_eq!(tree.query_selector_units(&units), None);
    assert_eq!(tree.query_selector("div"), Some(target));
    tree.set_html_document(true);
    assert_eq!(tree.query_selector("DIV"), Some(target));
}
