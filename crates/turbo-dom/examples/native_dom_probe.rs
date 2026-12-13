//! DOM tree semantic probes. This measures the Rust API, not WPT JS bindings.
use serde_json::json;
use turbo_dom::Tree;

fn main() {
    let mut tree = Tree::parse("<!doctype html><body><main></main></body>");
    let main = tree.query_selector("main").expect("main fixture");
    let first = tree.create_element("div");
    let second = tree.create_element("span");
    tree.append_child(main, first);
    tree.append_child(main, second);
    let appended = tree.children(main) == [first, second]
        && tree.parent(first) == Some(main)
        && tree.parent(second) == Some(main);

    tree.insert_before(main, second, Some(first));
    let reordered = tree.children(main) == [second, first]
        && tree.parent(first) == Some(main)
        && tree.parent(second) == Some(main);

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
    let cases = [
        ("append children preserves order and parents", appended),
        ("insertBefore moves an existing child", reordered),
        (
            "insertBefore transfers fragment children",
            fragment_inserted,
        ),
        ("removeChild detaches a child", removed),
    ];
    let results: Vec<_> = cases
        .into_iter()
        .map(|(name, pass)| json!({"name": name, "status": if pass { "pass" } else { "fail" }}))
        .collect();
    println!(
        "{}",
        json!({"engine":"Rust native core", "kind":"spec-derived Rust API probes, not WPT execution", "results":results})
    );
}
