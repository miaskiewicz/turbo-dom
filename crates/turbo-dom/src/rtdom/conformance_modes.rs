use super::{DomConformance, Tree};
fn units(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

#[test]
fn conformance_mode_is_per_tree_and_invalidates_query_and_pi_caches() {
    let mut chrome = Tree::parse("<svg viewBox='x'></svg>");
    let mut spec = Tree::parse("<svg viewBox='x'></svg>");
    let svg = spec.query_selector("svg").unwrap();
    assert_eq!(chrome.dom_conformance(), DomConformance::Chrome158);
    assert_eq!(spec.query_selector_all("[viewbox]").len(), 1);
    spec.set_dom_conformance(DomConformance::Spec);
    spec.set_dom_conformance(DomConformance::Spec);
    assert!(spec.is_spec_mode());
    assert!(spec.query_selector_all("[viewbox]").is_empty());
    assert!(spec.matches(svg, "[viewBox]"));
    assert_eq!(chrome.query_selector_all("[viewbox]").len(), 1);
    let pi = spec.create_processing_instruction("x", "a=\"1\" x=\"2\" c=\"3\"");
    let names = |tree: &Tree| {
        tree.processing_instruction_attributes(pi)
            .unwrap()
            .into_iter()
            .map(|(key, _)| String::from_utf16(&key).unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&spec), ["a", "x", "c"]);
    spec.set_dom_conformance(DomConformance::Chrome158);
    assert_eq!(names(&spec), ["c", "a", "x"]);
    spec.set_dom_conformance(DomConformance::Spec);
    assert_eq!(names(&spec), ["a", "x", "c"]);
    spec.set_text_content_utf16(pi, &units("a=\"1\">junk"));
    assert!(spec
        .processing_instruction_attributes(pi)
        .unwrap()
        .is_empty());
    spec.set_dom_conformance(DomConformance::Chrome158);
    assert_eq!(names(&spec), ["a"]);
    chrome.set_dom_conformance(DomConformance::Spec);
    assert!(chrome.query_selector_all("[viewbox]").is_empty());
}

#[test]
fn attribute_qualified_priority_changes_reads_writes_and_removal() {
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        let mut tree = Tree::parse("<div></div>");
        tree.set_dom_conformance(mode);
        let owner = tree.query_selector("div").unwrap();
        tree.set_attribute_ns_units(
            owner,
            Some(&units("urn:x")),
            &units("p:x"),
            &units("namespaced"),
        );
        tree.set_attribute_ns_units(owner, None, &units("p:x"), &units("plain"));
        let spec = mode == DomConformance::Spec;
        let expected = if spec { "namespaced" } else { "plain" };
        assert_eq!(tree.get_attribute(owner, "p:x"), Some(expected));
        assert_eq!(
            tree.get_attribute_units(owner, &units("p:x")),
            Some(units(expected))
        );
        assert_eq!(
            tree.get_attribute_utf16(owner, "p:x"),
            Some(units(expected))
        );
        assert_eq!(
            tree.attribute_by_qualified_units(owner, &units("p:x"))
                .unwrap()
                .namespace,
            if spec { Some(units("urn:x")) } else { None }
        );
        tree.set_attribute(owner, "p:x", "changed");
        assert_eq!(tree.get_attribute(owner, "p:x"), Some("changed"));
        tree.set_attribute_units(owner, &units("p:x"), &units("again"));
        assert_eq!(
            tree.get_attribute_units(owner, &units("p:x")),
            Some(units("again"))
        );
        tree.remove_attribute(owner, "p:x");
        assert_eq!(
            tree.get_attribute(owner, "p:x"),
            Some(if spec { "plain" } else { "namespaced" })
        );
        tree.remove_attribute_units(owner, &units("p:x"));
        assert_eq!(tree.get_attribute(owner, "p:x"), None);
    }
}

#[test]
fn replacement_attribute_name_is_independent_of_chrome_slot_name() {
    for mode in [DomConformance::Chrome158, DomConformance::Spec] {
        for warm in [false, true] {
            let mut tree = Tree::parse("<div></div>");
            tree.set_dom_conformance(mode);
            let owner = tree.query_selector("div").unwrap();
            tree.set_attribute_ns_units(owner, Some(&units("urn:x")), &units("p:x"), &units("old"));
            if warm {
                tree.attribute_node(owner, Some("urn:x"), "x");
            }
            let replacement = tree.create_attribute(Some("urn:x"), "q:x", "new");
            let old = tree
                .set_attribute_node(owner, replacement)
                .unwrap()
                .unwrap();
            assert_eq!(tree.attribute_owner(old), None);
            assert_eq!(
                tree.attribute_data_units(replacement)
                    .unwrap()
                    .qualified_name,
                units("q:x")
            );
            let spec = mode == DomConformance::Spec;
            assert_eq!(
                tree.get_attribute(owner, "p:x"),
                if spec { None } else { Some("new") }
            );
            assert_eq!(
                tree.get_attribute(owner, "q:x"),
                if spec { Some("new") } else { None }
            );
            assert_eq!(
                tree.attribute_data_units(old).unwrap().qualified_name,
                units(if spec || warm { "p:x" } else { "q:x" })
            );
        }
    }
}

#[test]
fn sensitive_dom_attribute_flags_match_exactly_and_follow_tree_policy() {
    let mut tree = Tree::parse("<input type='TeXt' data-v='AbC-x y'>");
    let input = tree.query_selector("input").unwrap();
    assert!(tree.query_selector_all_checked("[type=TEXT s]").is_err());
    assert!(tree.query_selector_all("[type=TeXt s]").is_empty());
    tree.set_dom_conformance(DomConformance::Spec);
    for (selector, expected) in [
        ("[type=TEXT]", true),
        ("[type=TEXT i]", true),
        ("[type=TEXT s]", false),
        ("[type=TeXt S]", true),
        (r#"[type=TeXt \73]"#, true),
        (r#"[data-v="AbC-x y" s]"#, true),
        (r#"[data-v="abc-x y" s]"#, false),
        (r#"[data-v^="Ab" s]"#, true),
        (r#"[data-v^="ab" s]"#, false),
        (r#"[data-v$="y" s]"#, true),
        (r#"[data-v$="Y" s]"#, false),
        (r#"[data-v*="C-x" s]"#, true),
        (r#"[data-v*="c-x" s]"#, false),
        (r#"[data-v~="y" s]"#, true),
        (r#"[data-v~="Y" s]"#, false),
        (r#"[data-v|="AbC" s]"#, true),
        (r#"[data-v|="abc" s]"#, false),
    ] {
        assert_eq!(tree.matches(input, selector), expected, "{selector}");
        assert_eq!(
            tree.matches_units(input, &units(selector)),
            expected,
            "units {selector}"
        );
    }
    assert_eq!(tree.query_selector_all("[type=TeXt s]").len(), 1);
    tree.set_dom_conformance(DomConformance::Chrome158);
    assert!(tree.query_selector_all("[type=TeXt s]").is_empty());
    tree.set_dom_conformance(DomConformance::Spec);
    assert_eq!(tree.query_selector_all("[type=TeXt s]").len(), 1);
}
