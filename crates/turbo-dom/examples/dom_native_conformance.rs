//! Independent, standard-linked native Tree API conformance observations.
//! Run: `cargo run -p turbo-dom --example dom_native_conformance`
//! `--self-test` runs one case to validate harness wiring, not the battery.
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use turbo_dom::rtdom::serialize::{serialize_inner, serialize_outer};
use turbo_dom::rtdom::tree::NodeType;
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

fn character_data_boundaries() -> Value {
    let mut t = Tree::parse("<main></main>");
    let text = t.create_text_node_utf16(&[65, 0xd83d, 0xde00, 66]);
    json!({"empty_at_start":t.substring_data_utf16(text,0,0),"empty_at_end":t.substring_data_utf16(text,4,u32::MAX as usize),"tail_clamped":t.substring_data_utf16(text,2,u32::MAX as usize),"single_surrogate":t.substring_data_utf16(text,1,1),"unchanged":t.node_value_utf16(text).unwrap()})
}

fn character_data_split_edges() -> Value {
    let mut t = Tree::parse("<main><i></i></main>");
    let root = t.query_selector("main").unwrap();
    let marker = t.query_selector("i").unwrap();
    let attached = t.create_text_node_utf16(&[65, 0xd83d, 0xde00]);
    t.insert_before(root, attached, Some(marker));
    let attached_tail = t.split_text_utf16(attached, 3);
    let detached = t.create_text_node_utf16(&[0xd800, 66]);
    let detached_tail = t.split_text_utf16(detached, 0);
    json!({"attached_head":t.node_value_utf16(attached).unwrap(),"attached_tail":t.node_value_utf16(attached_tail).unwrap(),"attached_order":t.next_sibling(attached)==Some(attached_tail)&&t.next_sibling(attached_tail)==Some(marker),"attached_parent":t.parent(attached_tail)==Some(root),"detached_head":t.node_value_utf16(detached).unwrap(),"detached_tail":t.node_value_utf16(detached_tail).unwrap(),"detached_parents":[t.parent(detached).is_none(),t.parent(detached_tail).is_none()]})
}

fn character_data_replace_edges() -> Value {
    let mut t = Tree::parse("<main></main>");
    let text = t.create_text_node_utf16(&[65, 0xd83d, 0xde00, 66]);
    t.replace_data_utf16(text, 0, 0, &[0xd800]);
    let prefix = t.node_value_utf16(text).unwrap();
    t.replace_data_utf16(text, 5, 0, &[0xdc00]);
    let appended = t.node_value_utf16(text).unwrap();
    t.replace_data_utf16(text, 2, u32::MAX as usize, &[88]);
    json!({"prefix":prefix,"appended":appended,"clamped_replacement":t.node_value_utf16(text).unwrap()})
}

fn attribute_namespace_prefix_identity() -> Value {
    let mut t = Tree::parse("<div></div>");
    let e = t.query_selector("div").unwrap();
    t.set_attribute_ns(e, Some("urn:a"), "p:flag", "one");
    let attr = t.attribute_node(e, Some("urn:a"), "flag").unwrap();
    t.set_attribute_ns(e, Some("urn:a"), "q:flag", "two");
    let same = t.attribute_node(e, Some("urn:a"), "flag") == Some(attr);
    let data = t.attribute_data(attr).unwrap();
    let updated = json!({"same":same,"name":data.qualified_name.to_string(),"prefix":data.prefix.as_deref(),"value":data.value.to_string(),"old":t.get_attribute(e,"p:flag"),"fresh":t.get_attribute(e,"q:flag")});
    t.remove_attribute_ns(e, Some("urn:a"), "flag");
    let detached = t.attribute_owner(attr).is_none();
    t.set_attribute_ns(e, Some("urn:a"), "q:flag", "three");
    let next = t.attribute_node(e, Some("urn:a"), "flag").unwrap();
    json!({"updated":updated,"detached":detached,"new_identity":next!=attr,"new_name":t.attribute_data(next).unwrap().qualified_name.to_string(),"old_value":t.node_value(attr)})
}

fn attribute_empty_namespace() -> Value {
    let mut t = Tree::parse("<div></div>");
    let e = t.query_selector("div").unwrap();
    t.set_attribute_ns(e, Some(""), "data-x", "one");
    let attr = t.attribute_node(e, None, "data-x").unwrap();
    t.set_attribute_ns(e, None, "data-x", "two");
    let same = t.attribute_node(e, Some(""), "data-x") == Some(attr);
    let value = t.get_attribute_ns(e, Some(""), "data-x");
    t.remove_attribute_ns(e, Some(""), "data-x");
    json!({"same":same,"value":value,"removed":t.get_attribute_ns(e,None,"data-x").is_none(),"detached":t.attribute_owner(attr).is_none(),"detached_value":t.node_value(attr)})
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

fn cycle_and_detach() -> Value {
    let mut t = Tree::parse("<main><div id=a><span id=b></span></div></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    t.append_child(b, a);
    let cycle_rejected = t.parent(a) == Some(root) && t.parent(b) == Some(a);
    t.remove_child(root, a);
    let detached = t.parent(a).is_none() && t.parent(b) == Some(a);
    t.append_child(root, a);
    json!({"cycle_rejected":cycle_rejected,"detached":detached,"identity":t.get_element_by_id("b")==Some(b),"restored":t.parent(a)==Some(root)})
}
fn replace_all() -> Value {
    let mut t = Tree::parse("<main><i id=a></i><b id=b></b><u id=c></u></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    t.replace_children(root, &[c, a]);
    json!({"order":ids(&t,&t.children(root)),"removed":t.parent(b).is_none(),"same":[t.parent(a)==Some(root),t.parent(c)==Some(root)]})
}
fn attribute_ownership() -> Value {
    let mut t = Tree::parse("<div id=a></div><div id=b></div>");
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let attr = t.create_attribute(None, "title", "one");
    let attached = t.set_attribute_node(a, attr).is_ok();
    let in_use = t.set_attribute_node(b, attr).err();
    let wrong_remove = t.remove_attribute_node(b, attr).err();
    t.remove_attribute_node(a, attr).unwrap();
    let detached = t.attribute_owner(attr).is_none();
    t.set_attribute_node(b, attr).unwrap();
    json!({"attached":attached,"in_use":in_use,"wrong_remove":wrong_remove,"detached":detached,"new_owner":t.attribute_owner(attr)==Some(b),"value":t.get_attribute(b,"title")})
}
fn attribute_node_identity() -> Value {
    let mut t = Tree::parse("<div id=x title=old></div>");
    let el = t.get_element_by_id("x").unwrap();
    let attr = t.attribute_node(el, None, "title").unwrap();
    t.set_attribute(el, "title", "new");
    let same = t.attribute_node(el, None, "title") == Some(attr);
    let value = t.node_value(attr);
    t.remove_attribute(el, "title");
    json!({"same":same,"value":value,"detached":t.attribute_owner(attr).is_none(),"removed":t.get_attribute(el,"title").is_none()})
}
fn utf16_lone_units() -> Value {
    let mut t = Tree::parse("<main></main>");
    let root = t.query_selector("main").unwrap();
    let node = t.create_text_node_utf16(&[0xd800, 65, 0xdc00]);
    t.append_child(root, node);
    t.replace_data_utf16(node, 1, 1, &[66, 67]);
    let before = t.node_value_utf16(node);
    let split = t.split_text_utf16(node, 1);
    json!({"before":before,"head":t.node_value_utf16(node),"tail":t.node_value_utf16(split),"content":t.text_content_utf16(root)})
}
fn selectors_structural() -> Value {
    let mut t = Tree::parse(
        "<main><p id=a class=x></p><span id=b></span><p id=c class=x></p><p id=d></p></main>",
    );
    let root = t.query_selector("main").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    let before = ids(&t, &t.query_selector_all("p:nth-of-type(2)"));
    let not = ids(&t, &t.query_selector_all("p:not(.x)"));
    t.insert_before(root, c, t.first_child(root));
    json!({"before":before,"not":not,"after":ids(&t,&t.query_selector_all("p:nth-of-type(2)")),"closest":t.closest(c,"main")==Some(root)})
}
fn namespace_elements() -> Value {
    use turbo_dom::rtdom::tree::Namespace;
    let mut t = Tree::parse("<main></main>");
    let parent = t.query_selector("main").unwrap();
    let svg = t.create_element_ns("svg", Namespace::Svg);
    let circle = t.create_element_ns("circle", Namespace::Svg);
    t.append_child(svg, circle);
    t.append_child(parent, svg);
    json!({"svg_ns":t.namespace_uri(svg),"circle_ns":t.namespace_uri(circle),"circle_name":t.local_name(circle),"parent":t.parent(circle)==Some(svg)})
}
fn html_table_parser() -> Value {
    let t = Tree::parse("<!doctype html><table><tr><td>one<td>two</table>");
    let table = t.query_selector("table").unwrap();
    json!({"inner":serialize_inner(&t,table),"cells":t.query_selector_all("td").iter().map(|&h|t.text_content(h)).collect::<Vec<_>>()})
}
fn html_serialization_kinds() -> Value {
    let mut t = Tree::parse("<div id=x><br><script></script></div>");
    let root = t.get_element_by_id("x").unwrap();
    let script = t.query_selector("script").unwrap();
    let text = t.create_text_node("a<b&&c>d");
    t.append_child(script, text);
    let comment = t.create_comment("note");
    t.append_child(root, comment);
    json!({"inner":serialize_inner(&t,root),"comment":t.node_value(comment)})
}
fn mutation_records() -> Value {
    let mut t = Tree::parse("<main><i id=a></i><b id=b></b><u id=c></u></main><aside></aside>");
    let source = t.query_selector("main").unwrap();
    let dest = t.query_selector("aside").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    t.start_recording();
    t.append_child(dest, b);
    let events = t.take_mutation_events();
    json!({"count":events.len(),"remove_target":events[0].record.target()==source,"removed":events[0].record.removed()==[b],"previous":events[0].previous_sibling==Some(a),"next":events[0].next_sibling==Some(c),"insert_target":events[1].record.target()==dest,"added":events[1].record.added()==[b]})
}

fn insertion_matrix() -> Value {
    let mut failures = Vec::new();
    for first in 0..4 {
        for second in 0..4 {
            for third in 0..4 {
                let mut tree =
                    Tree::parse("<main><i id=a></i><i id=b></i><i id=c></i><i id=d></i></main>");
                let parent = tree.query_selector("main").unwrap();
                let handles = ["a", "b", "c", "d"].map(|id| tree.get_element_by_id(id).unwrap());
                let mut expected = vec![0usize, 1, 2, 3];
                for (step, moving) in [first, second, third].into_iter().enumerate() {
                    let anchor = (first + second + third + step) % 4;
                    tree.insert_before(parent, handles[moving], Some(handles[anchor]));
                    if moving != anchor {
                        let from = expected.iter().position(|&i| i == moving).unwrap();
                        expected.remove(from);
                        let to = expected.iter().position(|&i| i == anchor).unwrap();
                        expected.insert(to, moving);
                    }
                }
                let want: Vec<_> = expected.iter().map(|&i| ["a", "b", "c", "d"][i]).collect();
                let actual = ids(&tree, &tree.children(parent));
                if actual != want || handles.iter().any(|&h| tree.parent(h) != Some(parent)) {
                    failures.push(
                        json!({"moves":[first,second,third],"expected":want,"actual":actual}),
                    );
                }
            }
        }
    }
    json!({"sequences":64,"failures":failures})
}
fn escaping_matrix() -> Value {
    let examples = [
        ("", "", ""),
        ("&", "&amp;", "&amp;"),
        ("<", "&lt;", "&lt;"),
        (">", "&gt;", "&gt;"),
        ("\"", "\"", "&quot;"),
        ("\u{a0}", "&nbsp;", "&nbsp;"),
        ("a b", "a b", "a b"),
        ("&<>", "&amp;&lt;&gt;", "&amp;&lt;&gt;"),
        ("🦀", "🦀", "🦀"),
        ("\n", "\n", "\n"),
    ];
    let mut failures = Vec::new();
    for (input, text, attr) in examples {
        let mut tree = Tree::parse("<div></div>");
        let root = tree.query_selector("div").unwrap();
        let span = tree.create_element("span");
        tree.set_attribute(span, "title", input);
        let child = tree.create_text_node(input);
        tree.append_child(span, child);
        tree.append_child(root, span);
        let actual = serialize_inner(&tree, root);
        let expected = format!("<span title=\"{attr}\">{text}</span>");
        if actual != expected {
            failures.push(json!({"input":input,"expected":expected,"actual":actual}));
        }
    }
    json!({"values":examples.len(),"failures":failures})
}

fn detached_subtree() -> Value {
    let mut t = Tree::parse("<main><section id=a><em id=b></em></section><p id=c></p></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    t.remove_child(root, a);
    let detached = t.parent(a).is_none() && t.parent(b) == Some(a) && t.children(a) == [b];
    let lookup_absent = t.get_element_by_id("a").is_none() && t.get_element_by_id("b").is_none();
    t.insert_before(root, a, Some(c));
    json!({"detached":detached,"lookup_absent":lookup_absent,"restored":[t.parent(a)==Some(root),t.parent(b)==Some(a)],"order":ids(&t,&t.children(root))})
}

fn empty_fragment() -> Value {
    let mut t = Tree::parse("<main><i id=a></i><b id=b></b></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let frag = t.create_document_fragment();
    t.insert_before(root, frag, Some(b));
    json!({"order":ids(&t,&t.children(root)),"fragment_empty":t.children(frag).is_empty(),"fragment_detached":t.parent(frag).is_none(),"neighbors":[t.next_sibling(a)==Some(b),t.previous_sibling(b)==Some(a)]})
}

fn fragment_transfer() -> Value {
    let mut t = Tree::parse(
        "<main><i id=a></i></main><aside><b id=b></b></aside><footer id=dest></footer>",
    );
    let left = t.query_selector("main").unwrap();
    let right = t.query_selector("aside").unwrap();
    let dest = t.get_element_by_id("dest").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let frag = t.create_document_fragment();
    t.append_child(frag, b);
    t.append_child(frag, a);
    let before = ids(&t, &t.children(frag));
    t.append_child(dest, frag);
    json!({"before":before,"after":ids(&t,&t.children(dest)),"sources_empty":[t.children(left).is_empty(),t.children(right).is_empty()],"parents":[t.parent(a)==Some(dest),t.parent(b)==Some(dest)],"fragment_empty":t.children(frag).is_empty()})
}

fn replace_children_empty() -> Value {
    let mut t = Tree::parse("<main><i id=a></i><b id=b></b></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    t.replace_children(root, &[]);
    json!({"empty":t.children(root).is_empty(),"detached":[t.parent(a).is_none(),t.parent(b).is_none()],"lookups_absent":[t.get_element_by_id("a").is_none(),t.get_element_by_id("b").is_none()]})
}

fn text_content_empty() -> Value {
    let mut t = Tree::parse("<main><i id=a>text</i><b id=b></b></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    t.set_text_content(root, "");
    json!({"empty":t.children(root).is_empty(),"text":t.text_content(root),"detached":[t.parent(a).is_none(),t.parent(b).is_none()]})
}

fn fragment_mutation_records() -> Value {
    let mut t = Tree::parse("<main><span id=end></span></main>");
    let root = t.query_selector("main").unwrap();
    let end = t.get_element_by_id("end").unwrap();
    let frag = t.create_document_fragment();
    let a = t.create_element("i");
    let b = t.create_element("b");
    t.append_child(frag, a);
    t.append_child(frag, b);
    t.start_recording();
    t.insert_before(root, frag, Some(end));
    let events = t.take_mutation_events();
    if events.len() != 2 {
        return json!({"count":events.len()});
    }
    json!({"count":events.len(),"fragment_target":events[0].record.target()==frag,"fragment_removed":events[0].record.removed()==[a,b],"fragment_neighbors":[events[0].previous_sibling.is_none(),events[0].next_sibling.is_none()],"root_target":events[1].record.target()==root,"root_added":events[1].record.added()==[a,b],"root_neighbors":[events[1].previous_sibling.is_none(),events[1].next_sibling==Some(end)]})
}

fn attribute_mutation_values() -> Value {
    let mut t = Tree::parse("<div id=x data-a=old></div>");
    let el = t.get_element_by_id("x").unwrap();
    t.start_recording();
    t.set_attribute(el, "data-a", "new");
    t.set_attribute(el, "data-b", "b");
    t.remove_attribute(el, "data-a");
    let events = t.take_mutation_events();
    json!({"count":events.len(),"targets":events.iter().map(|e|e.record.target()==el).collect::<Vec<_>>(),"names":events.iter().map(|e|e.record.attribute_name()).collect::<Vec<_>>(),"old_values":events.iter().map(|e|e.record.old_value()).collect::<Vec<_>>(),"final_values":[t.get_attribute(el,"data-a"),t.get_attribute(el,"data-b")]})
}

fn character_mutation_values() -> Value {
    let mut t = Tree::parse("<main></main>");
    let root = t.query_selector("main").unwrap();
    let text = t.create_text_node("ab");
    t.append_child(root, text);
    t.start_recording();
    t.append_data(text, "c");
    t.replace_data(text, 1, 1, "Z");
    t.delete_data(text, 0, 1);
    let events = t.take_mutation_events();
    json!({"count":events.len(),"targets":events.iter().map(|e|e.record.target()==text).collect::<Vec<_>>(),"old_values":events.iter().map(|e|e.record.old_value()).collect::<Vec<_>>(),"final_value":t.node_value(text)})
}

fn child_before_viable() -> Value {
    let mut t = Tree::parse("<main><i id=a></i><i id=b></i><i id=c></i><i id=d></i></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    t.before(c, &[b, a]);
    json!({"order":ids(&t,&t.children(root)),"parents":[t.parent(a)==Some(root),t.parent(b)==Some(root),t.parent(c)==Some(root)]})
}
fn child_after_viable() -> Value {
    let mut t =
        Tree::parse("<main><i id=a></i><i id=b></i><i id=c></i><i id=d></i><i id=e></i></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    let d = t.get_element_by_id("d").unwrap();
    t.after(b, &[c, d, a]);
    json!({"order":ids(&t,&t.children(root)),"parents":[t.parent(a)==Some(root),t.parent(c)==Some(root),t.parent(d)==Some(root)]})
}
fn child_replace_self_and_moves() -> Value {
    let mut t =
        Tree::parse("<main><i id=a></i><i id=b></i><i id=c></i><i id=d></i><i id=e></i></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let d = t.get_element_by_id("d").unwrap();
    t.replace_with(b, &[b, d, a]);
    json!({"order":ids(&t,&t.children(root)),"parents":[t.parent(a)==Some(root),t.parent(b)==Some(root),t.parent(d)==Some(root)]})
}
fn child_detached_noop() -> Value {
    let mut t = Tree::parse("<main><i id=a></i><i id=b></i></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let detached = t.create_element("div");
    t.before(detached, &[a]);
    t.after(detached, &[b]);
    t.replace_with(detached, &[a, b]);
    json!({"order":ids(&t,&t.children(root)),"parents":[t.parent(a)==Some(root),t.parent(b)==Some(root),t.parent(detached).is_none()]})
}

fn child_duplicate_records() -> Value {
    let mut t = Tree::parse("<main><i id=a></i><i id=b></i></main><aside><i id=x></i></aside>");
    let dest = t.query_selector("aside").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let x = t.get_element_by_id("x").unwrap();
    t.start_recording();
    t.before(x, &[a, b, a]);
    let records = t.take_mutation_events();
    let added: Vec<_> = records
        .iter()
        .filter(|e| e.record.target() == dest)
        .flat_map(|e| e.record.added().iter().copied())
        .collect();
    json!({"order":ids(&t,&t.children(dest)),"added":ids(&t,&added)})
}

fn child_fragments_and_duplicates() -> Value {
    fn scenario(fragment_first: bool) -> Value {
        let mut t = Tree::parse("<main><i id=x></i></main><aside><i id=a></i><i id=b></i></aside>");
        let root = t.query_selector("main").unwrap();
        let a = t.get_element_by_id("a").unwrap();
        let b = t.get_element_by_id("b").unwrap();
        let x = t.get_element_by_id("x").unwrap();
        let f = t.create_document_fragment();
        t.append_child(f, a);
        t.append_child(f, b);
        t.start_recording();
        if fragment_first {
            t.before(x, &[f, a, f]);
        } else {
            t.before(x, &[a, f, f]);
        }
        let events = t.take_mutation_events();
        let added: Vec<_> = events
            .iter()
            .filter(|e| e.record.target() == root)
            .flat_map(|e| e.record.added().iter().copied())
            .collect();
        json!({"order":ids(&t,&t.children(root)),"added":ids(&t,&added),"drained":t.children(f).is_empty()})
    }
    let mut t = Tree::parse("<main><i id=a></i><i id=b></i><i id=c></i></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    t.start_recording();
    t.replace_children(root, &[a, b, a]);
    let events = t.take_mutation_events();
    let last = events.last().unwrap();
    json!({"fragment_first":scenario(true),"node_first":scenario(false),"replace":{"order":ids(&t,&t.children(root)),"added":ids(&t,last.record.added()),"removed":ids(&t,last.record.removed()),"c_detached":t.parent(c).is_none()}})
}

fn attribute_same_value_records() -> Value {
    let mut t = Tree::parse("<div id=x data-a=one></div>");
    let el = t.get_element_by_id("x").unwrap();
    t.start_recording();
    t.set_attribute(el, "data-a", "one");
    t.set_attribute(el, "data-a", "one");
    t.remove_attribute(el, "data-missing");
    t.remove_attribute(el, "data-a");
    let events = t.take_mutation_events();
    json!({"count":events.len(),"targets":events.iter().map(|e|e.record.target()==el).collect::<Vec<_>>(),"names":events.iter().map(|e|e.record.attribute_name()).collect::<Vec<_>>(),"old_values":events.iter().map(|e|e.record.old_value()).collect::<Vec<_>>(),"final_value":t.get_attribute(el,"data-a")})
}

fn character_same_value_records() -> Value {
    let mut t = Tree::parse("<main></main>");
    let root = t.query_selector("main").unwrap();
    let text = t.create_text_node("ab");
    t.append_child(root, text);
    t.start_recording();
    t.append_data(text, "");
    t.replace_data(text, 0, 1, "a");
    let events = t.take_mutation_events();
    json!({"count":events.len(),"targets":events.iter().map(|e|e.record.target()==text).collect::<Vec<_>>(),"old_values":events.iter().map(|e|e.record.old_value()).collect::<Vec<_>>(),"final_value":t.node_value(text)})
}

fn empty_fragment_records() -> Value {
    let mut t = Tree::parse("<main></main>");
    let root = t.query_selector("main").unwrap();
    let frag = t.create_document_fragment();
    let marker = t.create_element("i");
    t.start_recording();
    t.append_child(root, frag);
    let empty_events = t.take_mutation_events();
    t.append_child(root, marker);
    let positive_events = t.take_mutation_events();
    json!({"empty_count":empty_events.len(),"positive_count":positive_events.len(),"positive_target":positive_events.first().is_some_and(|e|e.record.target()==root),"positive_added":positive_events.first().is_some_and(|e|e.record.added()==[marker]),"fragment_detached":t.parent(frag).is_none()})
}

fn self_insert_records() -> Value {
    let mut t = Tree::parse("<main><i id=a></i><b id=b></b><u id=c></u></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    t.start_recording();
    t.insert_before(root, b, Some(b));
    let events = t.take_mutation_events();
    if events.len() != 2 {
        return json!({"count":events.len()});
    }
    json!({"count":events.len(),"order":ids(&t,&t.children(root)),"targets":[events[0].record.target()==root,events[1].record.target()==root],"removed":events[0].record.removed()==[b],"added":events[1].record.added()==[b],"neighbors":[events[0].previous_sibling==Some(a),events[0].next_sibling==Some(c),events[1].previous_sibling==Some(a),events[1].next_sibling==Some(c)]})
}

fn split_text_record_order() -> Value {
    let mut t = Tree::parse("<main><i id=end></i></main>");
    let root = t.query_selector("main").unwrap();
    let end = t.get_element_by_id("end").unwrap();
    let text = t.create_text_node_utf16(&[65, 55357, 56832, 66]);
    t.insert_before(root, text, Some(end));
    t.start_recording();
    let tail = t.split_text_utf16(text, 2);
    let events = t.take_mutation_events_utf16();
    json!({"head":t.node_value_utf16(text),"tail":t.node_value_utf16(tail),"adjacent":t.next_sibling(text)==Some(tail)&&t.next_sibling(tail)==Some(end),"count":events.len(),"character_first":events.first().is_some_and(|e|e.event.record.target()==text&&e.old_value.as_deref()==Some(&[65,55357,56832,66])),"insert_second":events.get(1).is_some_and(|e|e.event.record.target()==root&&e.event.record.added()==[tail]&&e.event.previous_sibling==Some(text)&&e.event.next_sibling==Some(end))})
}
fn cdata_split_records() -> Value {
    let mut t = Tree::parse("<main><i id=end></i></main>");
    let root = t.query_selector("main").unwrap();
    let end = t.get_element_by_id("end").unwrap();
    let cdata = t.create_cdata_section_utf16(&[65, 55357, 56832, 66]);
    t.insert_before(root, cdata, Some(end));
    t.start_recording();
    let tail = t.split_text_utf16(cdata, 2);
    let events = t.take_mutation_events_utf16();
    let detached = t.create_cdata_section_utf16(&[55296, 66]);
    let detached_tail = t.split_text_utf16(detached, 0);
    json!({"types":[t.node_type(cdata)==NodeType::CDataSection,t.node_type(tail)==NodeType::CDataSection,t.node_type(detached_tail)==NodeType::CDataSection],"head":t.node_value_utf16(cdata),"tail":t.node_value_utf16(tail),"detached":t.node_value_utf16(detached_tail),"adjacent":t.next_sibling(cdata)==Some(tail)&&t.next_sibling(tail)==Some(end),"detached_parent":t.parent(detached_tail).is_none(),"count":events.len(),"character_first":events.first().is_some_and(|e|e.event.record.target()==cdata&&e.old_value.as_deref()==Some(&[65,55357,56832,66])),"insert_second":events.get(1).is_some_and(|e|e.event.record.target()==root&&e.event.record.added()==[tail]&&e.event.previous_sibling==Some(cdata)&&e.event.next_sibling==Some(end))})
}

fn adjacent_text_mutations() -> Value {
    let mut t = Tree::parse("<main></main>");
    let root = t.query_selector("main").unwrap();
    let first = t.create_text_node_utf16(&[55296, 65, 56320]);
    let second = t.create_text_node_utf16(&[90]);
    t.append_child(root, first);
    t.append_child(root, second);
    t.start_recording();
    t.replace_data_utf16(first, 1, 1, &[66, 67]);
    t.replace_data_utf16(first, 0, 1, &[]);
    let events = t.take_mutation_events_utf16();
    json!({"first":t.node_value_utf16(first),"second":t.node_value_utf16(second),"adjacent":t.next_sibling(first)==Some(second),"old_values":events.iter().map(|e|e.old_value.clone()).collect::<Vec<_>>(),"targets":events.iter().map(|e|e.event.record.target()==first).collect::<Vec<_>>()})
}

fn detached_scope_selectors() -> Value {
    let mut t = Tree::parse("<main><section id=scope class=x><p id=a class=x></p><p id=b class=x></p><i><p id=c class=x></p></i></section><p id=outside class=x></p></main>");
    let main = t.query_selector("main").unwrap();
    let scope = t.get_element_by_id("scope").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let selector = ":scope > .x".encode_utf16().collect::<Vec<_>>();
    let before = ids(&t, &t.query_selector_all_from_units(scope, &selector));
    t.remove_child(main, scope);
    let document_after = ids(&t, &t.query_selector_all(".x"));
    let detached = ids(&t, &t.query_selector_all_from_units(scope, &selector));
    let matches = t.matches(a, "section > p.x");
    let closest = t.closest(a, "section") == Some(scope);
    t.insert_before(scope, b, Some(a));
    let reordered = ids(&t, &t.query_selector_all_from_units(scope, &selector));
    json!({"before":before,"document_after":document_after,"detached":detached,"matches":matches,"closest":closest,"reordered":reordered,"root_excluded":!t.query_selector_all_from_units(scope,&".x".encode_utf16().collect::<Vec<_>>()).contains(&scope)})
}

fn selector_static_order() -> Value {
    let mut t = Tree::parse("<main><p id=a class=x></p><i id=b class=x></i><p id=c></p></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    let old = t.query_selector_all("p, .x, #a");
    let before = ids(&t, &old);
    t.insert_before(root, c, Some(a));
    t.remove_child(root, b);
    let after = ids(&t, &t.query_selector_all("p, .x, #a"));
    json!({"before":before,"after":after,"snapshot_after":ids(&t,&old),"snapshot_identity":[old[0]==a,old[1]==b,old[2]==c],"removed_detached":t.parent(b).is_none()})
}

fn nested_text_content() -> Value {
    let mut t = Tree::parse("<main>before<span>inner<!--skip--><b>end</b></span>after</main>");
    let root = t.query_selector("main").unwrap();
    let span = t.query_selector("span").unwrap();
    let first = t.first_child(root).unwrap();
    let comment = t
        .children(span)
        .into_iter()
        .find(|&node| t.node_type_id(node) == 8)
        .unwrap();
    let instruction = t.create_processing_instruction("pi", "ignored");
    t.append_child(span, instruction);
    json!({"root_text":t.text_content(root),"span_text":t.text_content(span),"values":[t.node_value(root),t.node_value(first),t.node_value(comment),t.node_value(instruction)]})
}

fn template_text_content() -> Value {
    let t = Tree::parse("<main>one<template id=t><b>hidden</b></template>two</main>");
    let root = t.query_selector("main").unwrap();
    let template = t.get_element_by_id("t").unwrap();
    json!({"root_text":t.text_content(root),"template_text":t.text_content(template)})
}

fn replace_text_content() -> Value {
    let mut t = Tree::parse("<main><i id=a><em id=b>x</em></i><b id=c></b></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let c = t.get_element_by_id("c").unwrap();
    t.set_text_content(root, "new<&");
    let children = t.children(root);
    json!({"text":t.text_content(root),"children":children.len(),"first_type":children.first().map(|&n|t.node_type_id(n)),"detached":[t.parent(a).is_none(),t.parent(c).is_none()],"nested_identity":t.parent(b)==Some(a),"lookups_absent":[t.get_element_by_id("a").is_none(),t.get_element_by_id("b").is_none(),t.get_element_by_id("c").is_none()]})
}

fn character_text_content_identity() -> Value {
    let mut t = Tree::parse("<main></main>");
    let root = t.query_selector("main").unwrap();
    let text = t.create_text_node("old");
    let comment = t.create_comment("old comment");
    t.append_child(root, text);
    t.append_child(root, comment);
    t.set_text_content(text, "new text");
    t.set_text_content(comment, "new comment");
    json!({"values":[t.node_value(text),t.node_value(comment)],"root_text":t.text_content(root),"identities":t.children(root)==[text,comment],"parents":[t.parent(text)==Some(root),t.parent(comment)==Some(root)]})
}

fn element_namespace_move() -> Value {
    let mut t = Tree::parse("<main></main><aside></aside>");
    let main = t.query_selector("main").unwrap();
    let aside = t.query_selector("aside").unwrap();
    let cases = [
        (None, "MiXeD"),
        (Some("http://www.w3.org/1999/xhtml"), "p:MiXeD"),
        (Some("http://www.w3.org/2000/svg"), "s:MiXeD"),
        (Some("urn:custom"), "c:MiXeD"),
    ];
    let nodes = cases
        .iter()
        .map(|(ns, name)| t.create_element_namespace(*ns, name))
        .collect::<Vec<_>>();
    for &node in &nodes {
        t.append_child(main, node);
    }
    let row = |t: &Tree, node| {
        json!([
            t.namespace_uri(node),
            t.local_name(node),
            t.prefix(node),
            t.qualified_name(node),
            t.tag_name(node)
        ])
    };
    let before = nodes.iter().map(|&node| row(&t, node)).collect::<Vec<_>>();
    for &node in &nodes {
        t.append_child(aside, node);
    }
    json!({"before":before,"after":nodes.iter().map(|&node|row(&t,node)).collect::<Vec<_>>(),"parents":nodes.iter().map(|&node|t.parent(node)==Some(aside)).collect::<Vec<_>>(),"main_empty":t.children(main).is_empty()})
}

fn element_namespace_lone_units() -> Value {
    let mut t = Tree::parse("<main></main>");
    let root = t.query_selector("main").unwrap();
    let namespace = [117, 114, 110, 58, 0xd800];
    let qualified = "p:Node".encode_utf16().collect::<Vec<_>>();
    let node = t.create_element_namespace_units(Some(&namespace), &qualified);
    t.append_child(root, node);
    json!({"namespace":t.namespace_uri_utf16(node),"local":t.local_name_utf16(node),"prefix":t.prefix_utf16(node),"qualified":t.qualified_name_utf16(node),"tag":t.tag_name_utf16(node),"attached":t.parent(node)==Some(root)})
}

fn adjacent_html_positions() -> Value {
    let mut t = Tree::parse("<main><section id=target><i id=old></i></section></main>");
    let root = t.query_selector("main").unwrap();
    let target = t.get_element_by_id("target").unwrap();
    for (pos, html) in [
        ("BEFOREBEGIN", "<b id=before></b>"),
        ("afterbegin", "<b id=start></b>"),
        ("beforeend", "<b id=end></b>"),
        ("AFTEREND", "<b id=after></b>"),
        ("invalid", "<b id=bad></b>"),
    ] {
        t.insert_adjacent_html(target, pos, html);
    }
    let html = t.query_selector("html").unwrap();
    t.insert_adjacent_html(html, "beforebegin", "<i id=bad_doc></i>");
    t.insert_adjacent_html(html, "afterend", "<i id=bad_doc></i>");
    json!({"outer":ids(&t,&t.children(root)),"inner":ids(&t,&t.children(target)),"invalid_absent":t.get_element_by_id("bad").is_none(),"document_stable":t.parent(html)==Some(t.root())&&t.get_element_by_id("bad_doc").is_none()})
}
fn adjacent_html_utf16_records() -> Value {
    let mut t = Tree::parse("<main><i id=end></i></main>");
    let root = t.query_selector("main").unwrap();
    let end = t.get_element_by_id("end").unwrap();
    let units = [
        60, 98, 62, 0xd800, 60, 47, 98, 62, 60, 117, 62, 89, 60, 47, 117, 62,
    ];
    t.start_recording();
    t.insert_adjacent_html_utf16(root, "afterbegin", &units);
    let children = t.children(root);
    let events = t.take_mutation_events();
    json!({"count":events.len(),"children":children.len(),"text":children.first().map(|&n|t.text_content_utf16(n)),"batch":events.first().is_some_and(|e|e.record.target()==root&&e.record.added()==&children[..children.len().min(2)]&&e.previous_sibling.is_none()&&e.next_sibling==Some(end)),"tail":children.last()==Some(&end)})
}

fn sibling_parent_boundaries() -> Value {
    let mut t = Tree::parse("<main><i id=a></i>text<!--note--><b id=b></b></main><aside></aside>");
    let root = t.query_selector("main").unwrap();
    let aside = t.query_selector("aside").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    let text = t.next_sibling(a).unwrap();
    let comment = t.next_sibling(text).unwrap();
    let initial = [
        t.first_child(root) == Some(a),
        t.last_child(root) == Some(b),
        t.previous_sibling(a).is_none(),
        t.next_sibling(b).is_none(),
        t.previous_sibling(comment) == Some(text),
        t.next_sibling(comment) == Some(b),
    ];
    t.remove_child(root, a);
    t.remove_child(root, b);
    let detached = [
        t.parent(a).is_none(),
        t.previous_sibling(a).is_none(),
        t.next_sibling(a).is_none(),
        t.parent(b).is_none(),
        t.previous_sibling(b).is_none(),
        t.next_sibling(b).is_none(),
    ];
    let remaining = [
        t.first_child(root) == Some(text),
        t.last_child(root) == Some(comment),
        t.previous_sibling(text).is_none(),
        t.next_sibling(comment).is_none(),
        t.next_sibling(text) == Some(comment),
        t.previous_sibling(comment) == Some(text),
    ];
    t.append_child(aside, b);
    t.insert_before(aside, a, Some(b));
    let moved = [
        t.parent(a) == Some(aside),
        t.parent(b) == Some(aside),
        t.first_child(aside) == Some(a),
        t.last_child(aside) == Some(b),
        t.next_sibling(a) == Some(b),
        t.previous_sibling(b) == Some(a),
    ];
    json!({"initial":initial,"detached":detached,"remaining":remaining,"moved":moved})
}

fn adjacent_element_positions() -> Value {
    let mut t = Tree::parse("<main><section id=target><i id=old></i></section></main>");
    let root = t.query_selector("main").unwrap();
    let target = t.get_element_by_id("target").unwrap();
    let mut placed = Vec::new();
    for (pos, id) in [
        ("BEFOREBEGIN", "before"),
        ("afterbegin", "start"),
        ("beforeend", "end"),
        ("AFTEREND", "after"),
    ] {
        let el = t.create_element("b");
        t.set_attribute(el, "id", id);
        placed.push(t.insert_adjacent_element(target, pos, el));
    }
    let bad = t.create_element("b");
    let text = t.create_text_node("x");
    let detached = t.create_element("i");
    let html = t.query_selector("html").unwrap();
    let rejected = [
        !t.insert_adjacent_element(target, "invalid", bad),
        !t.insert_adjacent_element(detached, "beforebegin", bad),
        !t.insert_adjacent_element(target, "beforeend", text),
        !t.insert_adjacent_element(html, "beforebegin", bad),
    ];
    json!({"outer":ids(&t,&t.children(root)),"inner":ids(&t,&t.children(target)),"placed":placed,"rejected":rejected,"unmoved":[t.parent(bad).is_none(),t.parent(text).is_none(),t.parent(html)==Some(t.root())]})
}
fn adjacent_element_move_records() -> Value {
    let mut t = Tree::parse("<main><i id=a></i><i id=target></i><i id=b></i></main>");
    let root = t.query_selector("main").unwrap();
    let a = t.get_element_by_id("a").unwrap();
    let target = t.get_element_by_id("target").unwrap();
    let b = t.get_element_by_id("b").unwrap();
    t.start_recording();
    let placed = t.insert_adjacent_element(target, "afterend", a);
    let events = t.take_mutation_events();
    json!({"placed":placed,"order":ids(&t,&t.children(root)),"count":events.len(),"removed":events.first().is_some_and(|e|e.record.target()==root&&e.record.removed()==[a]&&e.previous_sibling.is_none()&&e.next_sibling==Some(target)),"added":events.get(1).is_some_and(|e|e.record.target()==root&&e.record.added()==[a]&&e.previous_sibling==Some(target)&&e.next_sibling==Some(b))})
}

fn processing_instruction_node_value() -> Value {
    let mut t = Tree::parse("<main></main>");
    let root = t.query_selector("main").unwrap();
    let pi = t.create_processing_instruction_utf16("pi", &[0xd800, 65]);
    t.append_child(root, pi);
    t.start_recording();
    t.set_node_value(pi, "new");
    t.set_node_value(root, "ignored");
    let events = t.take_mutation_events_utf16();
    json!({"value":t.node_value_utf16(pi),"target":t.processing_instruction_target(pi),"same_parent":t.parent(pi)==Some(root),"child_count":t.children(root).len(),"count":events.len(),"record_target":events.first().is_some_and(|e|e.event.record.target()==pi),"old":events.first().and_then(|e|e.old_value.clone())})
}

fn toggle_attribute_case_and_records() -> Value {
    let mut t = Tree::parse("<main><div id=x hidden=seed></div><svg id=s></svg></main>");
    let html = t.get_element_by_id("x").unwrap();
    let svg = t.get_element_by_id("s").unwrap();
    t.start_recording();
    let results = [
        t.toggle_attribute_with_html_document(html, "HIDDEN", None, true),
        t.toggle_attribute_with_html_document(html, "HIDDEN", Some(true), true),
        t.toggle_attribute_with_html_document(html, "HIDDEN", Some(true), true),
        t.toggle_attribute_with_html_document(html, "HIDDEN", Some(false), true),
        t.toggle_attribute_with_html_document(html, "HIDDEN", Some(false), true),
    ];
    let records = t.take_mutation_events();
    let foreign = t.toggle_attribute_with_html_document(svg, "VIEWBOX", None, true);
    let xhtml = t.create_element_namespace(Some("http://www.w3.org/1999/xhtml"), "div");
    let xml = t.toggle_attribute_with_html_document(xhtml, "HIDDEN", None, false);
    json!({"results":results,"names":records.iter().map(|e|e.record.attribute_name()).collect::<Vec<_>>(),"old_values":records.iter().map(|e|e.record.old_value()).collect::<Vec<_>>(),"targets":records.iter().map(|e|e.record.target()==html).collect::<Vec<_>>(),"foreign":[foreign,t.has_attribute(svg,"VIEWBOX"),t.has_attribute(svg,"viewbox")],"xml":[xml,t.has_attribute(xhtml,"HIDDEN"),t.has_attribute(xhtml,"hidden")]})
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
        Case{id:"dom-cycle-detach",spec:"https://dom.spec.whatwg.org/#concept-node-ensure-pre-insertion-validity",expected:json!({"cycle_rejected":true,"detached":true,"identity":true,"restored":true}),run:cycle_and_detach},
        Case{id:"dom-replace-children",spec:"https://dom.spec.whatwg.org/#concept-node-replace-all",expected:json!({"order":["c","a"],"removed":true,"same":[true,true]}),run:replace_all},
        Case{id:"dom-attr-ownership-errors",spec:"https://dom.spec.whatwg.org/#concept-element-attributes-set-value",expected:json!({"attached":true,"in_use":"InUseAttributeError","wrong_remove":"NotFoundError","detached":true,"new_owner":true,"value":"one"}),run:attribute_ownership},
        Case{id:"dom-attr-node-identity",spec:"https://dom.spec.whatwg.org/#concept-attribute-change",expected:json!({"same":true,"value":"new","detached":true,"removed":true}),run:attribute_node_identity},
        Case{id:"dom-lone-surrogate-data",spec:"https://dom.spec.whatwg.org/#concept-cd-replace",expected:json!({"before":[55296,66,67,56320],"head":[55296],"tail":[66,67,56320],"content":[55296,66,67,56320]}),run:utf16_lone_units},
        Case{id:"dom-selector-structural",spec:"https://www.w3.org/TR/selectors-4/#structural-pseudos",expected:json!({"before":["c"],"not":["d"],"after":["a"],"closest":true}),run:selectors_structural},
        Case{id:"dom-element-namespace",spec:"https://dom.spec.whatwg.org/#dom-document-createelementns",expected:json!({"svg_ns":"http://www.w3.org/2000/svg","circle_ns":"http://www.w3.org/2000/svg","circle_name":"circle","parent":true}),run:namespace_elements},
        Case{id:"html-table-tree-builder",spec:"https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-intable",expected:json!({"inner":"<tbody><tr><td>one</td><td>two</td></tr></tbody>","cells":["one","two"]}),run:html_table_parser},
        Case{id:"html-raw-and-void",spec:"https://html.spec.whatwg.org/multipage/parsing.html#serialising-html-fragments",expected:json!({"inner":"<br><script>a<b&&c>d</script><!--note-->","comment":"note"}),run:html_serialization_kinds},
        Case{id:"dom-mutation-record-order",spec:"https://dom.spec.whatwg.org/#concept-node-remove",expected:json!({"count":2,"remove_target":true,"removed":true,"previous":true,"next":true,"insert_target":true,"added":true}),run:mutation_records},
        Case{id:"dom-insertion-matrix",spec:"https://dom.spec.whatwg.org/#concept-node-pre-insert",expected:json!({"sequences":64,"failures":[]}),run:insertion_matrix},
        Case{id:"html-escaping-matrix",spec:"https://html.spec.whatwg.org/multipage/parsing.html#serialising-html-fragments",expected:json!({"values":10,"failures":[]}),run:escaping_matrix},
        Case{id:"html-adjacent-element-positions",spec:"https://html.spec.whatwg.org/multipage/dynamic-markup-insertion.html#dom-element-insertadjacentelement",expected:json!({"outer":["before","target","after"],"inner":["start","old","end"],"placed":[true,true,true,true],"rejected":[true,true,true,true],"unmoved":[true,true,true]}),run:adjacent_element_positions},
        Case{id:"html-adjacent-element-move-records",spec:"https://html.spec.whatwg.org/multipage/dynamic-markup-insertion.html#dom-element-insertadjacentelement",expected:json!({"placed":true,"order":["target","a","b"],"count":2,"removed":true,"added":true}),run:adjacent_element_move_records},
        Case{id:"html-adjacent-positions",spec:"https://html.spec.whatwg.org/multipage/dynamic-markup-insertion.html#dom-element-insertadjacenthtml",expected:json!({"outer":["before","target","after"],"inner":["start","old","end"],"invalid_absent":true,"document_stable":true}),run:adjacent_html_positions},
        Case{id:"html-adjacent-utf16-records",spec:"https://html.spec.whatwg.org/multipage/dynamic-markup-insertion.html#dom-element-insertadjacenthtml",expected:json!({"count":1,"children":3,"text":[55296],"batch":true,"tail":true}),run:adjacent_html_utf16_records},
        Case{id:"dom-toggle-attribute-case-records",spec:"https://dom.spec.whatwg.org/#dom-element-toggleattribute",expected:json!({"results":[false,true,true,false,false],"names":["hidden","hidden","hidden"],"old_values":["seed",null,""],"targets":[true,true,true],"foreign":[true,true,false],"xml":[true,true,false]}),run:toggle_attribute_case_and_records},
        Case{id:"dom-pi-node-value",spec:"https://dom.spec.whatwg.org/#dom-node-nodevalue",expected:json!({"value":[110,101,119],"target":"pi","same_parent":true,"child_count":1,"count":1,"record_target":true,"old":[55296,65]}),run:processing_instruction_node_value},
        Case{id:"dom-cdata-split-records",spec:"https://dom.spec.whatwg.org/#concept-text-split",expected:json!({"types":[true,true,true],"head":[65,55357],"tail":[56832,66],"detached":[55296,66],"adjacent":true,"detached_parent":true,"count":2,"character_first":true,"insert_second":true}),run:cdata_split_records},
        Case{id:"dom-split-text-record-order",spec:"https://dom.spec.whatwg.org/#concept-text-split",expected:json!({"head":[65,55357],"tail":[56832,66],"adjacent":true,"count":2,"character_first":true,"insert_second":true}),run:split_text_record_order},
        Case{id:"dom-adjacent-text-mutations",spec:"https://dom.spec.whatwg.org/#concept-cd-replace",expected:json!({"first":[66,67,56320],"second":[90],"adjacent":true,"old_values":[[55296,65,56320],[55296,66,67,56320]],"targets":[true,true]}),run:adjacent_text_mutations},
        Case{id:"dom-characterdata-boundaries",spec:"https://dom.spec.whatwg.org/#dom-characterdata-substringdata",expected:json!({"empty_at_start":[],"empty_at_end":[],"tail_clamped":[56832,66],"single_surrogate":[55357],"unchanged":[65,55357,56832,66]}),run:character_data_boundaries},
        Case{id:"dom-characterdata-split-edges",spec:"https://dom.spec.whatwg.org/#concept-text-split",expected:json!({"attached_head":[65,55357,56832],"attached_tail":[],"attached_order":true,"attached_parent":true,"detached_head":[],"detached_tail":[55296,66],"detached_parents":[true,true]}),run:character_data_split_edges},
        Case{id:"dom-characterdata-replace-edges",spec:"https://dom.spec.whatwg.org/#concept-cd-replace",expected:json!({"prefix":[55296,65,55357,56832,66],"appended":[55296,65,55357,56832,66,56320],"clamped_replacement":[55296,65,88]}),run:character_data_replace_edges},
        Case{id:"dom-child-fragments-duplicates",spec:"https://dom.spec.whatwg.org/#concept-node-convert-nodes-into-node",expected:json!({"fragment_first":{"order":["b","a","x"],"added":["b","a"],"drained":true},"node_first":{"order":["a","b","x"],"added":["a","b"],"drained":true},"replace":{"order":["b","a"],"added":["b","a"],"removed":["c"],"c_detached":true}}),run:child_fragments_and_duplicates},
        Case{id:"dom-child-duplicate-records",spec:"https://dom.spec.whatwg.org/#concept-node-convert-nodes-into-node",expected:json!({"order":["b","a","x"],"added":["b","a"]}),run:child_duplicate_records},
        Case{id:"dom-child-before-viable",spec:"https://dom.spec.whatwg.org/#dom-childnode-before",expected:json!({"order":["b","a","c","d"],"parents":[true,true,true]}),run:child_before_viable},
        Case{id:"dom-child-after-viable",spec:"https://dom.spec.whatwg.org/#dom-childnode-after",expected:json!({"order":["b","c","d","a","e"],"parents":[true,true,true]}),run:child_after_viable},
        Case{id:"dom-child-replace-self-moves",spec:"https://dom.spec.whatwg.org/#dom-childnode-replacewith",expected:json!({"order":["b","d","a","c","e"],"parents":[true,true,true]}),run:child_replace_self_and_moves},
        Case{id:"dom-child-detached-noop",spec:"https://dom.spec.whatwg.org/#dom-childnode-replacewith",expected:json!({"order":["a","b"],"parents":[true,true,true]}),run:child_detached_noop},
        Case{id:"dom-detached-subtree",spec:"https://dom.spec.whatwg.org/#concept-node-remove",expected:json!({"detached":true,"lookup_absent":true,"restored":[true,true],"order":["a","c"]}),run:detached_subtree},
        Case{id:"dom-empty-fragment-insert",spec:"https://dom.spec.whatwg.org/#concept-node-insert",expected:json!({"order":["a","b"],"fragment_empty":true,"fragment_detached":true,"neighbors":[true,true]}),run:empty_fragment},
        Case{id:"dom-fragment-transfer",spec:"https://dom.spec.whatwg.org/#concept-node-insert",expected:json!({"before":["b","a"],"after":["b","a"],"sources_empty":[true,true],"parents":[true,true],"fragment_empty":true}),run:fragment_transfer},
        Case{id:"dom-replace-children-empty",spec:"https://dom.spec.whatwg.org/#concept-node-replace-all",expected:json!({"empty":true,"detached":[true,true],"lookups_absent":[true,true]}),run:replace_children_empty},
        Case{id:"dom-text-content-empty",spec:"https://dom.spec.whatwg.org/#dom-node-textcontent",expected:json!({"empty":true,"text":"","detached":[true,true]}),run:text_content_empty},
        Case{id:"dom-fragment-mutation-records",spec:"https://dom.spec.whatwg.org/#concept-node-insert",expected:json!({"count":2,"fragment_target":true,"fragment_removed":true,"fragment_neighbors":[true,true],"root_target":true,"root_added":true,"root_neighbors":[true,true]}),run:fragment_mutation_records},
        Case{id:"dom-attribute-mutation-old-values",spec:"https://dom.spec.whatwg.org/#concept-element-attributes-change",expected:json!({"count":3,"targets":[true,true,true],"names":["data-a","data-b","data-a"],"old_values":["old",null,"new"],"final_values":[null,"b"]}),run:attribute_mutation_values},
        Case{id:"dom-character-mutation-old-values",spec:"https://dom.spec.whatwg.org/#concept-cd-replace",expected:json!({"count":3,"targets":[true,true,true],"old_values":["ab","abc","aZc"],"final_value":"Zc"}),run:character_mutation_values},
        Case{id:"dom-attribute-same-value-records",spec:"https://dom.spec.whatwg.org/#concept-element-attributes-change",expected:json!({"count":3,"targets":[true,true,true],"names":["data-a","data-a","data-a"],"old_values":["one","one","one"],"final_value":null}),run:attribute_same_value_records},
        Case{id:"dom-character-same-value-records",spec:"https://dom.spec.whatwg.org/#concept-cd-replace",expected:json!({"count":2,"targets":[true,true],"old_values":["ab","ab"],"final_value":"ab"}),run:character_same_value_records},
        Case{id:"dom-empty-fragment-records",spec:"https://dom.spec.whatwg.org/#concept-node-insert",expected:json!({"empty_count":0,"positive_count":1,"positive_target":true,"positive_added":true,"fragment_detached":true}),run:empty_fragment_records},
        Case{id:"dom-self-insert-records",spec:"https://dom.spec.whatwg.org/#concept-node-pre-insert",expected:json!({"count":2,"order":["a","b","c"],"targets":[true,true],"removed":true,"added":true,"neighbors":[true,true,true,true]}),run:self_insert_records},
        Case{id:"dom-attr-ns-prefix-identity",spec:"https://dom.spec.whatwg.org/#dom-element-setattributens",expected:json!({"updated":{"same":true,"name":"p:flag","prefix":"p","value":"two","old":"two","fresh":null},"detached":true,"new_identity":true,"new_name":"q:flag","old_value":"two"}),run:attribute_namespace_prefix_identity},
        Case{id:"dom-attr-empty-namespace",spec:"https://dom.spec.whatwg.org/#dom-element-setattributens",expected:json!({"same":true,"value":"two","removed":true,"detached":true,"detached_value":"two"}),run:attribute_empty_namespace},
        Case{id:"dom-detached-scope-selectors",spec:"https://dom.spec.whatwg.org/#dom-parentnode-queryselectorall",expected:json!({"before":["a","b"],"document_after":["outside"],"detached":["a","b"],"matches":true,"closest":true,"reordered":["b","a"],"root_excluded":true}),run:detached_scope_selectors},
        Case{id:"dom-selector-static-order",spec:"https://dom.spec.whatwg.org/#dom-parentnode-queryselectorall",expected:json!({"before":["a","b","c"],"after":["c","a"],"snapshot_after":["a","b","c"],"snapshot_identity":[true,true,true],"removed_detached":true}),run:selector_static_order},
        Case{id:"dom-nested-text-content",spec:"https://dom.spec.whatwg.org/#dom-node-textcontent",expected:json!({"root_text":"beforeinnerendafter","span_text":"innerend","values":[null,"before","skip","ignored"]}),run:nested_text_content},
        Case{id:"dom-template-text-content",spec:"https://dom.spec.whatwg.org/#dom-node-textcontent",expected:json!({"root_text":"onetwo","template_text":""}),run:template_text_content},
        Case{id:"dom-replace-text-content",spec:"https://dom.spec.whatwg.org/#dom-node-textcontent",expected:json!({"text":"new<&","children":1,"first_type":3,"detached":[true,true],"nested_identity":true,"lookups_absent":[true,true,true]}),run:replace_text_content},
        Case{id:"dom-character-text-content-identity",spec:"https://dom.spec.whatwg.org/#dom-node-textcontent",expected:json!({"values":["new text","new comment"],"root_text":"new text","identities":true,"parents":[true,true]}),run:character_text_content_identity},
        Case{id:"dom-element-namespace-move",spec:"https://dom.spec.whatwg.org/#dom-document-createelementns",expected:json!({"before":[[null,"MiXeD",null,"MiXeD","MiXeD"],["http://www.w3.org/1999/xhtml","MiXeD","p","p:MiXeD","P:MIXED"],["http://www.w3.org/2000/svg","MiXeD","s","s:MiXeD","s:MiXeD"],["urn:custom","MiXeD","c","c:MiXeD","c:MiXeD"]],"after":[[null,"MiXeD",null,"MiXeD","MiXeD"],["http://www.w3.org/1999/xhtml","MiXeD","p","p:MiXeD","P:MIXED"],["http://www.w3.org/2000/svg","MiXeD","s","s:MiXeD","s:MiXeD"],["urn:custom","MiXeD","c","c:MiXeD","c:MiXeD"]],"parents":[true,true,true,true],"main_empty":true}),run:element_namespace_move},
        Case{id:"dom-element-namespace-lone-units",spec:"https://dom.spec.whatwg.org/#dom-document-createelementns",expected:json!({"namespace":[117,114,110,58,55296],"local":[78,111,100,101],"prefix":[112],"qualified":[112,58,78,111,100,101],"tag":[112,58,78,111,100,101],"attached":true}),run:element_namespace_lone_units},
        Case{id:"dom-sibling-parent-boundaries",spec:"https://dom.spec.whatwg.org/#concept-tree",expected:json!({"initial":[true,true,true,true,true,true],"detached":[true,true,true,true,true,true],"remaining":[true,true,true,true,true,true],"moved":[true,true,true,true,true,true]}),run:sibling_parent_boundaries},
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
        "Cycle rejection and retained subtree identity",
        "Replace all child nodes and retain identity",
        "Attribute node ownership and errors",
        "Attribute node identity after update and removal",
        "Lone surrogate character-data operations",
        "Structural selector results after reordering",
        "SVG element namespace and parentage",
        "HTML table insertion and implied elements",
        "Raw text, void elements and comments",
        "Removal and insertion mutation records",
        "Sixty-four insertion sequences and identity checks",
        "Ten text and attribute escaping controls",
        "Adjacent element positions and refusal",
        "Adjacent element move mutation records",
        "Adjacent HTML insertion positions",
        "Adjacent HTML UTF-16 mutation batch",
        "HTML toggleAttribute case and records",
        "Processing instruction nodeValue and records",
        "CDATA split type, units and records",
        "Split inside surrogate pair records",
        "Adjacent text mutation isolation",
        "CharacterData substring boundaries",
        "Text split at both edges",
        "CharacterData replacement boundaries",
        "Fragment and duplicate child arguments",
        "Duplicate nodes appear once in mutation record",
        "Before skips moved previous siblings",
        "After skips moved next siblings",
        "ReplaceWith moves its target and siblings",
        "Detached ChildNode operations do nothing",
        "Detached subtree identity and reinsertion",
        "Empty fragment insertion preserves neighbors",
        "Fragment moves children across parents",
        "Empty replaceChildren detaches children",
        "Empty textContent detaches children",
        "Fragment mutation batch and sibling context",
        "Attribute mutation old values and order",
        "CharacterData mutation old values and order",
        "Same-value attribute mutation records",
        "Same-value CharacterData mutation records",
        "Empty fragment records and positive control",
        "Self-insertion records and sibling context",
        "Namespaced attribute prefix and identity",
        "Empty namespace normalizes to null",
        "Detached scoped selector results and reordering",
        "Selector result order and static identity",
        "Nested text excludes comment and processing instruction",
        "Template content is separate from textContent",
        "Nonempty textContent replaces and detaches children",
        "Character node textContent preserves identity",
        "Element namespace metadata across moves",
        "Element namespace lone-surrogate units",
        "Sibling and parent boundaries across removal and moves",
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
