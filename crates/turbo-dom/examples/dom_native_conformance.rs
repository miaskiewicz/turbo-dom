//! Independent, standard-linked native Tree API conformance observations.
//! Run: cargo run -p turbo-dom --example dom_native_conformance
//! `--self-test` runs one case to validate harness wiring, not the battery.
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use turbo_dom::rtdom::serialize::{serialize_inner, serialize_outer};
use turbo_dom::{Handle, Tree};

struct Case {
    id: &'static str,
    spec: &'static str,
    expected: Value,
    run: fn() -> Value,
}

fn ids(tree: &Tree, nodes: &[Handle]) -> Vec<String> {
    nodes
        .iter()
        .map(|&n| tree.get_attribute(n, "id").unwrap_or("").to_owned())
        .collect()
}

fn node_moves() -> Value {
    let mut t =
        Tree::parse("<main><i id=a></i><b id=b></b><u id=c></u></main><aside id=target></aside>");
    let main = t.query_selector("main").unwrap();
    let target = t.query_selector("aside").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    t.insert_before(main, b, Some(b));
    let self_before = ids(&t, &t.children(main));
    t.append_child(target, b);
    json!({"self_before":self_before,"left":ids(&t,&t.children(main)),"right":ids(&t,&t.children(target)),"identity":t.get_element_by_id("b")==Some(b),"parent":t.parent(b)==Some(target),"siblings":[t.previous_sibling(c)==Some(a),t.next_sibling(a)==Some(c)]})
}

fn fragment() -> Value {
    let mut t = Tree::parse("<main><span id=end></span></main>");
    let root = t.query_selector("main").unwrap();
    let end = t.get_element_by_id("end").unwrap();
    let frag = t.create_document_fragment();
    let a = t.create_element("i");
    let b = t.create_element("b");
    t.set_attribute(a, "id", "a");
    t.set_attribute(b, "id", "b");
    t.append_child(frag, a);
    t.append_child(frag, b);
    t.insert_before(root, frag, Some(end));
    json!({"order":ids(&t,&t.children(root)),"drained":t.children(frag).is_empty(),"parents":[t.parent(a)==Some(root),t.parent(b)==Some(root)],"fragment_parent":t.parent(frag).is_none()})
}

fn mutations_queries() -> Value {
    let mut t = Tree::parse(
        "<main><div id=a class=x></div><div id=b></div><div id=c class=x></div></main>",
    );
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    let original = ids(&t, &t.query_selector_all(".x"));
    t.set_attribute(b, "class", "x");
    t.remove_attribute(a, "class");
    t.insert_before(root, c, Some(b));
    let changed = ids(&t, &t.query_selector_all(".x"));
    let first = ids(&t, &t.query_selector_all("main > div:first-child"));
    t.remove_child(root, c);
    json!({"original":original,"changed":changed,"first":first,"detached":t.parent(c).is_none(),"after_removal":ids(&t,&t.query_selector_all(".x"))})
}

fn attributes() -> Value {
    let mut t = Tree::parse("<svg></svg>");
    let e = t.query_selector("svg").unwrap();
    t.set_attribute_ns(e, Some("urn:a"), "p:flag", "one");
    t.set_attribute_ns(e, Some("urn:b"), "q:flag", "two");
    t.set_attribute_ns(e, None, "flag", "plain");
    let before = [
        t.get_attribute_ns(e, Some("urn:a"), "flag"),
        t.get_attribute_ns(e, Some("urn:b"), "flag"),
        t.get_attribute_ns(e, None, "flag"),
    ];
    t.set_attribute_ns(e, Some("urn:a"), "r:flag", "new");
    t.remove_attribute_ns(e, Some("urn:b"), "flag");
    json!({"before":before,"after":[t.get_attribute_ns(e,Some("urn:a"),"flag"),t.get_attribute_ns(e,Some("urn:b"),"flag"),t.get_attribute_ns(e,None,"flag")],"count":t.attributes_namespaced(e).len()})
}

fn character_data() -> Value {
    let mut t = Tree::parse("<main></main>");
    let root = t.query_selector("main").unwrap();
    let text = t.create_text_node_utf16(&[65, 0xd83d, 0xde00, 66]);
    t.append_child(root, text);
    let middle = t.substring_data_utf16(text, 1, 2);
    let tail = t.split_text_utf16(text, 2);
    let left = t.node_value_utf16(text).unwrap();
    let right = t.node_value_utf16(tail).unwrap();
    t.replace_data_utf16(tail, 0, 1, &[0x78]);
    json!({"middle":middle,"left":left,"right":right,"replacement":t.node_value_utf16(tail).unwrap(),"adjacent":t.next_sibling(text)==Some(tail)})
}

fn serialization() -> Value {
    let mut t = Tree::parse("<div id=root></div>");
    let root = t.get_element_by_id("root").unwrap();
    let text = t.create_text_node("<&>\u{a0}");
    let el = t.create_element("span");
    t.set_attribute(el, "title", "a\"&\u{a0}");
    t.append_child(el, text);
    t.append_child(root, el);
    json!({"inner":serialize_inner(&t,root),"outer":serialize_outer(&t,el)})
}

fn contextual_fragment() -> Value {
    let mut t = Tree::parse("<table><tbody id=x></tbody></table><select id=s></select>");
    let table = t.get_element_by_id("x").unwrap();
    let select = t.get_element_by_id("s").unwrap();
    t.set_inner_html(table, "<tr><td>A</td></tr>");
    t.set_inner_html(select, "<option>One</option><option>Two</option>");
    json!({"table":serialize_inner(&t,table),"select":serialize_inner(&t,select),"cell":t.query_selector("td").map(|h|t.text_content(h))})
}

fn selector_errors() -> Value {
    let t = Tree::parse("<main><p id=a></p></main>");
    json!({"match":t.query_selector_all_checked("main > p#a").map(|v|v.len()).ok(),"invalid":t.query_selector_all_checked("[").is_err(),"missing":t.query_selector_checked("#missing").ok().flatten().is_none()})
}

fn main() {
    // Case IDs and spec links are emitted with every observation.
    let cases = vec![
        Case{id:"dom-node-move",spec:"https://dom.spec.whatwg.org/#concept-node-pre-insert",expected:json!({"self_before":["a","b","c"],"left":["a","c"],"right":["b"],"identity":true,"parent":true,"siblings":[true,true]}),run:node_moves},
        Case{id:"dom-fragment-insert",spec:"https://dom.spec.whatwg.org/#concept-node-insert",expected:json!({"order":["a","b","end"],"drained":true,"parents":[true,true],"fragment_parent":true}),run:fragment},
        Case{id:"dom-selectors-after-mutation",spec:"https://dom.spec.whatwg.org/#dom-parentnode-queryselectorall",expected:json!({"original":["a","c"],"changed":["c","b"],"first":["a"],"detached":true,"after_removal":["b"]}),run:mutations_queries},
        Case{id:"dom-namespaced-attributes",spec:"https://dom.spec.whatwg.org/#concept-element-attributes-change",expected:json!({"before":["one","two","plain"],"after":["new",null,"plain"],"count":2}),run:attributes},
        Case{id:"dom-characterdata-utf16",spec:"https://dom.spec.whatwg.org/#interface-characterdata",expected:json!({"middle":[55357,56832],"left":[65,55357],"right":[56832,66],"replacement":[120,66],"adjacent":true}),run:character_data},
        Case{id:"html-fragment-serialization",spec:"https://html.spec.whatwg.org/multipage/parsing.html#serialising-html-fragments",expected:json!({"inner":"<span title=\"a&quot;&amp;&nbsp;\">&lt;&amp;&gt;&nbsp;</span>","outer":"<span title=\"a&quot;&amp;&nbsp;\">&lt;&amp;&gt;&nbsp;</span>"}),run:serialization},
        Case{id:"html-contextual-innerhtml",spec:"https://html.spec.whatwg.org/multipage/dynamic-markup-insertion.html#dom-element-innerhtml",expected:json!({"table":"<tr><td>A</td></tr>","select":"<option>One</option><option>Two</option>","cell":"A"}),run:contextual_fragment},
        Case{id:"dom-selector-errors",spec:"https://dom.spec.whatwg.org/#scope-match-a-selectors-string",expected:json!({"match":1,"invalid":true,"missing":true}),run:selector_errors},
    ];
    let self_test = std::env::args().skip(1).any(|s| s == "--self-test");
    let selected = if self_test { &cases[..1] } else { &cases[..] };
    let descriptions = [
        "Pre-insert identity and sibling order",
        "DocumentFragment insertion",
        "Selector results after mutation",
        "Namespace and local-name attribute identity",
        "CharacterData UTF-16 offsets and split",
        "HTML fragment serialization",
        "Context-sensitive innerHTML parsing",
        "Selector syntax errors and no match",
    ];
    let rows: Vec<_>=selected.iter().enumerate().map(|(index,case)| {
        let actual=catch_unwind(AssertUnwindSafe(case.run));
        match actual { Ok(actual)=>json!({"id":case.id,"description":descriptions[index],"spec":case.spec,"status":if actual==case.expected {"pass"}else{"fail"},"expected":case.expected,"actual":actual}), Err(_)=>json!({"id":case.id,"description":descriptions[index],"spec":case.spec,"status":"panic","expected":case.expected}) }
    }).collect();
    let failed = rows.iter().filter(|row| row["status"] != "pass").count();
    println!(
        "{}",
        json!({"schema":1,"suite":"native-tree-dom-html","mode":if self_test {"self-test"}else{"full"},"cases":rows,"failed":failed,"unsupported":["Web IDL exceptions and cross-document ownership belong to browser bindings", "MutationObserver microtask delivery and events are not Tree API operations", "This targeted battery is not the full WHATWG DOM or WPT corpus"]})
    );
    if failed > 0 {
        std::process::exit(1)
    }
}
