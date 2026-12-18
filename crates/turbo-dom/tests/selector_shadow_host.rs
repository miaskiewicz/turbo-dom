use turbo_dom::rtdom::node_ref::NodeRef;
use turbo_dom::Tree;

#[test]
fn plain_host_is_only_a_shadow_root_query_ancestor() {
    let mut tree = Tree::parse("<section id=host class=foo><article id=light></article></section>");
    let host = tree.query_selector("#host").unwrap();
    let shadow = tree.attach_shadow(host);
    let article = tree.create_element("article");
    let child = tree.create_element("b");
    tree.append_child(shadow, article);
    tree.append_child(article, child);
    let root = NodeRef::new(&tree, shadow);
    for (selector, expected) in [
        (":host > article", Some(article)),
        (":host article b", Some(child)),
        (":is(:host) > article", Some(article)),
        (":host", None),
        ("section > article", None),
        ("body :host > article", None),
        (":scope > article", None),
        (":host.foo > article", None),
        ("*:host > article", None),
        (":is(*:host) > article", None),
        ("*:is(:host) > article", Some(article)),
        (":is(:host#missing, .foo) > article", None),
        (":where(:host#missing, .foo) > article", None),
        (":is(:host#missing, :host) > article", Some(article)),
    ] {
        assert_eq!(
            root.query_selector(selector).map(|node| node.handle()),
            expected,
            "{selector}"
        );
        let units: Vec<_> = selector.encode_utf16().collect();
        assert_eq!(
            tree.query_selector_all_from_units(shadow, &units)
                .first()
                .copied(),
            expected,
            "{selector}"
        );
    }
    assert!(!tree.matches(host, ":host"));
    assert_eq!(tree.query_selector(":host > article"), None);
}
