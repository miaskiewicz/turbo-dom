use super::*;

fn reference(
    nav: &Navigator,
    h: Handle,
    parent: &ComputedStyle,
    cascade: &Cascade,
) -> ComputedStyle {
    let element = nav.subject(h);
    let mut cands = Vec::new();
    collect_presentational(element, &mut cands);
    collect_cellpadding(element, nav, h, &mut cands);
    collect_rules(cascade, nav, h, &mut cands);
    collect_tokens(element, cascade, &mut cands);
    collect_inline(element, &mut cands);
    finish_style(element, cands, parent)
}

#[test]
fn indexed_styles_match_full_cascade_with_hints_layers_and_scope_inputs() {
    let html = "<body><p id=a class=x></p><p id=b class=x></p><div class=x></div><div style='color:green'></div><div style=''></div><div t:style=''></div><table cellpadding=7><tr><td></td></tr></table><img width=23><svg><p></p><rect width=10></rect></svg><é-tag></é-tag></body>";
    let tree = crate::parse_html_tree(html);
    let view = tree_view::TreeView::new(&tree);
    let nav = Navigator::new(&view, tree_view::Roots::Document);
    let cascade = crate::build_cascade(
        "p, .x{color:red} div{width:3rem} #a{color:blue} @layer a{.x{background:green}}",
        "",
        TokenSet::default(),
    );
    let mut cache = StyleCache::default();
    let mut todo = nav.roots().to_vec();
    while let Some(h) = todo.pop() {
        todo.extend(nav.children(h));
        if tree.node_type(h) != turbo_dom::rtdom::tree::NodeType::Element {
            continue;
        }
        for parent in [
            ComputedStyle::default(),
            ComputedStyle::from_pairs([("color", "purple"), ("font-size", "17px")]),
        ] {
            for size in [16.0, 20.0, 16.0] {
                let _scope = crate::style::root_font_scope(size);
                assert_eq!(
                    resolve_style(&nav, h, &parent, &cascade, &mut cache),
                    reference(&nav, h, &parent, &cascade)
                );
            }
        }
    }
}

#[test]
fn style_cache_caps_fall_back_without_changing_results() {
    let mut html = String::from("<body>");
    for i in 0..40 {
        html.push_str(&format!("<x-{i} id=x{i}></x-{i}>"));
    }
    html.push_str("<x-0 id=again></x-0><é-tag></é-tag></body>");
    let tree = crate::parse_html_tree(&html);
    let view = tree_view::TreeView::new(&tree);
    let nav = Navigator::new(&view, tree_view::Roots::Document);
    let cascade = crate::build_cascade(
        "*{color:red} x-0{width:2rem} #again{height:3px}",
        "",
        TokenSet::default(),
    );
    let mut cache = StyleCache::default();
    for i in 0..40 {
        let h = tree.query_selector(&format!("#x{i}")).unwrap();
        let parent = ComputedStyle::from_pairs([("--key", i.to_string().as_str())]);
        assert_eq!(
            resolve_style(&nav, h, &parent, &cascade, &mut cache),
            reference(&nav, h, &parent, &cascade)
        );
    }
    assert_eq!(cache.by_tag.len(), 32);
    assert_eq!(cache.recent.len(), 32);
    let h = tree.query_selector("#again").unwrap();
    assert_eq!(
        resolve_style(&nav, h, &ComputedStyle::default(), &cascade, &mut cache),
        reference(&nav, h, &ComputedStyle::default(), &cascade)
    );
}

#[test]
fn non_ascii_dom_element_uses_full_rule_fallback() {
    let mut tree = crate::parse_html_tree("<body></body>");
    let owner = tree.query_selector("body").unwrap();
    let element = tree.create_element("é-tag");
    tree.append_child(owner, element);
    let view = tree_view::TreeView::new(&tree);
    let nav = Navigator::new(&view, tree_view::Roots::Document);
    let cascade = crate::build_cascade("*{color:red}", "", TokenSet::default());
    let mut cache = StyleCache::default();
    assert_eq!(
        resolve_style(
            &nav,
            element,
            &ComputedStyle::default(),
            &cascade,
            &mut cache
        ),
        reference(&nav, element, &ComputedStyle::default(), &cascade)
    );
    assert!(cache.by_tag.is_empty());
}
