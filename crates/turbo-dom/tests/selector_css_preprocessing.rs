use turbo_dom::Tree;

#[test]
fn selector_identifiers_use_css_whitespace_and_null_replacement() {
    let mut tree = Tree::parse("<div id=target></div><div id=other></div>");
    let target = tree.query_selector("#target").unwrap();
    for id in ["\u{2003}", "\u{a0}", "a\u{a0}b", "\u{fffd}", "ab\u{fffd}c"] {
        tree.set_attribute(target, "id", id);
        let selector = match id {
            "\u{fffd}" => "#\0".to_owned(),
            "ab\u{fffd}c" => "#ab\0c".to_owned(),
            _ => format!("#{id}"),
        };
        assert_eq!(tree.query_selector(&selector), Some(target), "{selector:?}");
        let units: Vec<u16> = selector.encode_utf16().collect();
        assert_eq!(
            tree.query_selector_all_from_units(tree.root(), &units)
                .as_ref(),
            &[target],
            "{selector:?}"
        );
    }
}

#[test]
fn non_css_space_is_not_an_escape_terminator_or_attribute_separator() {
    let mut tree = Tree::parse("<div id=target></div>");
    let target = tree.query_selector("#target").unwrap();
    tree.set_attribute(target, "id", "a\u{a0}");
    tree.set_attribute(target, "data-x", "q\u{a0}");
    for selector in ["#\\61\u{a0}", "[data-x=q\u{a0}]"] {
        assert_eq!(tree.query_selector(selector), Some(target), "{selector:?}");
        let units: Vec<u16> = selector.encode_utf16().collect();
        assert_eq!(
            tree.query_selector_all_from_units(tree.root(), &units)
                .as_ref(),
            &[target]
        );
    }
}
