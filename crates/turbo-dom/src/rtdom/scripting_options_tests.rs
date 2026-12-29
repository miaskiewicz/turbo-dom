//! Full-document scripting flags preserve units and token provenance.
use super::*;
use crate::rtdom::serialize::serialize_inner;
use crate::rtdom::SourcePosition;

fn element(tree: &Tree, id: &str) -> Option<Handle> {
    tree.handles()
        .find(|&node| tree.get_attribute(node, "id") == Some(id))
}

fn assert_noscript(tree: &Tree, scripting: bool) {
    let node = element(tree, "off").unwrap();
    let children = tree.children(node);
    assert_eq!(children.len(), 1);
    assert_eq!(element(tree, "hidden").is_none(), scripting);
    assert_eq!(
        tree.node_type(children[0]),
        if scripting {
            NodeType::Text
        } else {
            NodeType::Element
        }
    );
    assert!(element(tree, "after").is_some());
}

#[test]
fn scripting_options_scalar_pi_and_unit_fast_paths_agree() {
    for pi in ["", "<?note data?>"] {
        let html = format!("<!doctype html>{pi}<body><noscript id=off><b id=hidden>x</b></noscript><p id=after>end</p>");
        let units = html.encode_utf16().collect::<Vec<_>>();
        for scripting in [false, true] {
            let options = ParseOptions { scripting };
            let scalar = Tree::parse_with_processing_instructions_and_options(&html, options);
            let unit = Tree::parse_utf16_with_processing_instructions_and_options(&units, options);
            let positioned =
                Tree::parse_utf16_with_source_positions_and_processing_instructions_and_options(
                    &units, options,
                );
            for tree in [&scalar, &unit, &positioned] {
                assert_noscript(tree, scripting);
                assert!(tree.processing_instructions());
                assert_eq!(
                    serialize_inner(tree, tree.root()),
                    serialize_inner(&scalar, scalar.root())
                );
            }
            let plain = Tree::parse_utf16_with_options(&units, options);
            assert_noscript(&plain, scripting);
            assert!(!plain.processing_instructions());
        }
    }
}

#[test]
fn scripting_options_old_inert_methods_keep_markup() {
    let source =
        "<!doctype html><body><noscript id=off><b id=hidden>x</b></noscript><p id=after>end</p>";
    let units = source.encode_utf16().collect::<Vec<_>>();
    for tree in [
        Tree::parse(source),
        Tree::parse_utf16(&units),
        Tree::parse_with_processing_instructions(source),
        Tree::parse_utf16_with_processing_instructions(&units),
        Tree::parse_utf16_with_source_positions(&units),
        Tree::parse_utf16_with_source_positions_and_processing_instructions(&units),
    ] {
        assert_noscript(&tree, false);
    }
    // The existing ordinary srcdoc default was scripting-on; positions were off.
    assert_noscript(&Tree::parse_srcdoc_utf16(&units), true);
    assert_noscript(
        &Tree::parse_srcdoc_utf16_with_source_positions(&units),
        false,
    );
}

#[test]
fn scripting_options_srcdoc_preserves_no_quirks_with_both_policies() {
    let units = "<body><noscript id=off><b id=hidden>x</b></noscript><p id=after>end</p>"
        .encode_utf16()
        .collect::<Vec<_>>();
    for scripting in [false, true] {
        let options = ParseOptions { scripting };
        let ordinary = Tree::parse_srcdoc_utf16_with_options(&units, options);
        let positioned =
            Tree::parse_srcdoc_utf16_with_source_positions_and_options(&units, options);
        for tree in [&ordinary, &positioned] {
            assert_eq!(tree.compat_mode(), "CSS1Compat");
            assert_noscript(tree, scripting);
            assert_eq!(
                serialize_inner(tree, tree.root()),
                serialize_inner(&ordinary, ordinary.root())
            );
        }
        assert!(positioned
            .source_position(element(&positioned, "after").unwrap())
            .is_some());
    }
}

#[test]
fn scripting_options_raw_units_keep_lone_surrogates_bom_and_pi_text() {
    for code_units in [vec![0xfeff], vec![0xd800, 0x61, 0xdc00, 0xfeff]] {
        let mut payload = "<b id=hidden>".encode_utf16().collect::<Vec<_>>();
        payload.extend(code_units);
        payload.extend("\u{f0000}<?raw text?></b>".encode_utf16());
        let mut units = "<!doctype html><body><noscript id=off>"
            .encode_utf16()
            .collect::<Vec<_>>();
        units.extend(&payload);
        units.extend("</noscript><p id=after>end</p>".encode_utf16());
        let options = ParseOptions { scripting: true };
        for tree in [
            Tree::parse_utf16_with_options(&units, options),
            Tree::parse_utf16_with_processing_instructions_and_options(&units, options),
            Tree::parse_utf16_with_source_positions_and_processing_instructions_and_options(
                &units, options,
            ),
        ] {
            let node = element(&tree, "off").unwrap();
            assert_eq!(tree.text_content_utf16(node), payload);
            assert!(element(&tree, "hidden").is_none());
            assert!(tree
                .handles()
                .all(|node| tree.node_type(node) != NodeType::ProcessingInstruction));
        }
    }
}

#[test]
fn scripting_options_positions_use_original_units_after_raw_text() {
    let mut prefix = "<!doctype html>\r\n<body><?before data?><noscript id=off>"
        .encode_utf16()
        .collect::<Vec<_>>();
    prefix.extend([0xd800, 0x61, 0xdc00, 0xfeff]);
    prefix.extend("\u{1f600}\r\n<?raw?><script id=hidden>not a node</script></noscript><script id=after nonce=real>".encode_utf16());
    let token_end = prefix.len();
    let column = prefix.len() - prefix.iter().rposition(|&unit| unit == 10).unwrap();
    let mut units = prefix;
    units.extend("globalThis.ok=1</script><?after data?>".encode_utf16());
    let tree = Tree::parse_utf16_with_source_positions_and_processing_instructions_and_options(
        &units,
        ParseOptions { scripting: true },
    );
    let after = element(&tree, "after").unwrap();
    let expected = Some(SourcePosition {
        utf16_offset: token_end,
        line: 3,
        column,
    });
    assert_eq!(tree.source_position(after), expected);
    assert_eq!(tree.source_attribute_position(after, "nonce"), expected);
    assert_eq!(tree.source_attribute_position(after, "absent"), None);
    assert!(element(&tree, "hidden").is_none());
    assert_eq!(
        tree.handles()
            .filter(|&node| tree.node_type(node) == NodeType::ProcessingInstruction)
            .count(),
        2
    );
}

#[test]
fn scripting_options_head_noscript_uses_real_tree_builder_mode() {
    let source = "<!doctype html><head><noscript id=off><meta id=hidden name=x content=y></noscript></head><body><p id=after>end</p>";
    for scripting in [false, true] {
        let tree = Tree::parse_with_processing_instructions_and_options(
            source,
            ParseOptions { scripting },
        );
        assert_noscript(&tree, scripting);
    }
}
