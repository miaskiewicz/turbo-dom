//! DOM tree semantic probes. This measures the Rust API, not WPT JS bindings.
use serde_json::json;
use turbo_dom::Tree;

fn children_with_parent(
    tree: &Tree,
    parent: turbo_dom::Handle,
    children: &[turbo_dom::Handle],
) -> bool {
    tree.children(parent) == children
        && children
            .iter()
            .all(|&child| tree.parent(child) == Some(parent))
}
fn sibling_links(
    tree: &Tree,
    second: turbo_dom::Handle,
    b: turbo_dom::Handle,
    first: turbo_dom::Handle,
) -> bool {
    tree.previous_sibling(b) == Some(second)
        && tree.next_sibling(b) == Some(first)
        && tree.previous_sibling(second).is_none()
        && tree.next_sibling(first).is_none()
}

fn cases() -> [(&'static str, bool); 12] {
    let mut tree = Tree::parse("<!doctype html><body><main></main></body>");
    let main = tree.query_selector("main").expect("main fixture");
    let first = tree.create_element("div");
    let second = tree.create_element("span");
    tree.append_child(main, first);
    tree.append_child(main, second);
    let appended = children_with_parent(&tree, main, &[first, second]);

    tree.insert_before(main, second, Some(first));
    let reordered = children_with_parent(&tree, main, &[second, first]);

    let fragment = tree.create_document_fragment();
    let a = tree.create_element("a");
    let b = tree.create_element("b");
    tree.append_child(fragment, a);
    tree.append_child(fragment, b);
    tree.insert_before(main, fragment, Some(first));
    let fragment_inserted = tree.children(main) == [second, a, b, first]
        && tree.children(fragment).is_empty()
        && tree.parent(a) == Some(main)
        && tree.parent(b) == Some(main);

    tree.remove_child(main, a);
    let removed = tree.parent(a).is_none() && tree.children(main) == [second, b, first];
    let sibling_links = sibling_links(&tree, second, b, first);
    tree.insert_before(main, b, Some(b));
    let self_insert = tree.children(main) == [second, b, first];
    tree.append_child(main, second);
    let moved_to_end = tree.children(main) == [b, first, second];
    let other = tree.create_element("aside");
    tree.append_child(other, b);
    let moved_parent =
        tree.children(main) == [first, second] && children_with_parent(&tree, other, &[b]);
    tree.set_attribute(other, "data-x", "one");
    tree.set_attribute(other, "data-x", "two");
    let attribute_update = tree.get_attribute(other, "data-x") == Some("two");
    tree.remove_attribute(other, "data-x");
    let attribute_remove = tree.get_attribute(other, "data-x").is_none();
    tree.set_text_content(other, "new text");
    let text_replacement = tree.text_content(other) == "new text" && tree.parent(b).is_none();
    let fragment2 = tree.create_document_fragment();
    let c = tree.create_element("i");
    tree.append_child(fragment2, c);
    tree.append_child(main, fragment2);
    let fragment_append = tree.children(fragment2).is_empty()
        && tree.parent(c) == Some(main)
        && tree.children(main) == [first, second, c];
    [
        ("siblings track tree order", sibling_links),
        ("insertBefore self preserves order", self_insert),
        ("append existing child moves to end", moved_to_end),
        ("append moves child between parents", moved_parent),
        ("setAttribute replaces value", attribute_update),
        ("removeAttribute removes value", attribute_remove),
        (
            "textContent replaces and detaches children",
            text_replacement,
        ),
        ("append transfers fragment children", fragment_append),
        ("append children preserves order and parents", appended),
        ("insertBefore moves an existing child", reordered),
        (
            "insertBefore transfers fragment children",
            fragment_inserted,
        ),
        ("removeChild detaches a child", removed),
    ]
}

fn main() {
    let cases = cases();
    let results: Vec<_> = cases
        .into_iter()
        .map(|(name, pass)| json!({"name": name, "status": if pass { "pass" } else { "fail" }}))
        .collect();
    println!(
        "{}",
        json!({"engine":"Rust native core", "kind":"spec-derived Rust API probes, not WPT execution", "results":results})
    );
}
