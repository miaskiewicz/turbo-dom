//! The document fragment's first connected target, projected without DOM writes.
use super::*;

fn ranges<'i, 't>(
    input: &mut cssparser::Parser<'i, 't>,
    out: &mut Vec<(usize, usize)>,
) -> Result<(), cssparser::ParseError<'i, ()>> {
    use cssparser::Token;
    let mut colon = None;
    let mut double = false;
    while !input.is_exhausted() {
        let at = input.position().byte_index();
        match input.next_including_whitespace_and_comments()?.clone() {
            Token::Colon => {
                double = colon.is_some();
                colon = if double { None } else { Some(at) };
            }
            Token::Ident(name) => {
                if !double && name.eq_ignore_ascii_case("target") {
                    if let Some(start) = colon {
                        out.push((start, input.position().byte_index()));
                    }
                }
                colon = None;
                double = false;
            }
            Token::Function(_) | Token::ParenthesisBlock => {
                input.parse_nested_block(|nested| ranges(nested, out))?;
                colon = None;
                double = false;
            }
            Token::Comment(_) => (),
            _ => {
                colon = None;
                double = false;
            }
        }
    }
    Ok(())
}
fn pseudo_ranges(source: &str) -> Vec<(usize, usize)> {
    let mut input = cssparser::ParserInput::new(source);
    let mut parser = cssparser::Parser::new(&mut input);
    let mut out = Vec::new();
    let _ = ranges(&mut parser, &mut out);
    out
}
pub(super) fn applies(source: &str) -> bool {
    !pseudo_ranges(source).is_empty()
}
fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
fn fragment(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    let raw = url.fragment()?;
    if raw.is_empty() {
        return None;
    }
    let mut decoded = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(a), Some(b)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                decoded.push(a * 16 + b);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    Some(String::from_utf8_lossy(&decoded).into_owned())
}
pub(super) fn changed(before: &str, after: &str) -> bool {
    fragment(before) != fragment(after)
}
fn indicated(tree: &Tree, id: &str) -> Option<Handle> {
    tree.get_element_by_id(id).or_else(|| {
        tree.get_elements_by_tag_name("a")
            .into_iter()
            .find(|&node| {
                tree.namespace_id(node) == 0
                    && tree.get_attribute_ns_borrowed(node, None, "name") == Some(id)
            })
    })
}
fn project(tree: &Tree, anchor: Handle, source: &str, url: &str) -> String {
    let spans = pseudo_ranges(source);
    if spans.is_empty() {
        return source.to_owned();
    }
    let target = fragment(url).and_then(|id| indicated(tree, &id));
    let replacement = target
        .filter(|_| html_popover::selector_root(tree, anchor) == tree.root())
        .map_or_else(
            || ":not(*)".to_owned(),
            |target| format!(":is({})", html_popover::selector_path(tree, target)),
        );
    let mut result = String::new();
    let mut start = 0;
    for (from, to) in spans {
        result.push_str(&source[start..from]);
        result.push_str(&replacement);
        start = to;
    }
    result.push_str(&source[start..]);
    result
}
pub(super) fn selector(anchor: Handle, source: &str) -> Option<String> {
    let url = event_handlers::document_url();
    with_tree(|tree| project(tree, anchor, source, &url))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fragment_projection_tracks_first_target_and_detached_clones() {
        let mut tree = Tree::parse("<p id=one></p><p id=two></p><p id=one></p>");
        let root = tree.root();
        let first = tree.get_element_by_id("one").unwrap();
        let second = tree.get_element_by_id("two").unwrap();
        let one = project(&tree, root, ":target", "http://example.test/#one");
        assert_eq!(tree.query_selector(&one), Some(first));
        let two = project(&tree, root, ":target", "http://example.test/#two");
        assert_eq!(tree.query_selector(&two), Some(second));
        let detached = tree.create_element("div");
        tree.set_attribute(detached, "id", "one");
        let none = project(&tree, detached, ":target", "http://example.test/#one");
        assert!(!tree.matches(detached, &none));
        let foreign = tree.get_elements_by_tag_name("p")[0];
        tree.set_attribute_ns(foreign, Some("urn:foreign"), "id", "foreign-id");
        assert_eq!(indicated(&tree, "foreign-id"), None);
        let anchor = tree.create_element("a");
        let body = tree.get_elements_by_tag_name("body")[0];
        tree.append_child(body, anchor);
        tree.set_attribute_ns(anchor, Some("urn:foreign"), "name", "foreign-name");
        assert_eq!(indicated(&tree, "foreign-name"), None);
        tree.set_attribute(anchor, "name", "updated-foreign-name");
        assert_eq!(
            tree.get_attribute_ns_borrowed(anchor, Some("urn:foreign"), "name"),
            Some("updated-foreign-name")
        );
        assert_eq!(indicated(&tree, "updated-foreign-name"), None);
        let plain_anchor = tree.create_element("a");
        tree.set_attribute(plain_anchor, "name", "real-name");
        tree.append_child(body, plain_anchor);
        assert_eq!(indicated(&tree, "real-name"), Some(plain_anchor));
        assert_eq!(fragment("http://example.test/#a+b"), Some("a+b".into()));
        assert_eq!(fragment("http://example.test/#%6fne"), Some("one".into()));
        assert!(!applies("[data-value=':target']"));
        assert!(applies(r":t\61rget"));
        assert!(applies(":is(:target, p)"));
    }
}
