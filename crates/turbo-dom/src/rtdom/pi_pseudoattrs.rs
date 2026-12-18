//! XML pseudo-attribute parsing for processing instructions.
pub(super) type Attributes = Vec<(Vec<u16>, Vec<u16>)>;

#[path = "pi_blink_order.rs"]
mod blink_order;

fn xml_char(c: char) -> bool {
    matches!(c as u32, 0x9 | 0xa | 0xd | 0x20..=0xd7ff | 0xe000..=0xfffd | 0x10000..=0x0010_ffff)
}
fn name_start(c: char) -> bool {
    matches!(c as u32, 0x3a | 0x41..=0x5a | 0x5f | 0x61..=0x7a | 0xc0..=0xd6 | 0xd8..=0xf6 | 0xf8..=0x2ff | 0x370..=0x37d | 0x37f..=0x1fff | 0x200c..=0x200d | 0x2070..=0x218f | 0x2c00..=0x2fef | 0x3001..=0xd7ff | 0xf900..=0xfdcf | 0xfdf0..=0xfffd | 0x10000..=0xeffff)
}
fn name_char(c: char) -> bool {
    name_start(c)
        || matches!(c as u32, 0x2d | 0x2e | 0x30..=0x39 | 0xb7 | 0x300..=0x36f | 0x203f..=0x2040)
}
fn space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}
fn decode_value(value: &str, spec: bool) -> Option<Vec<u16>> {
    let mut out = String::new();
    let mut rest = value;
    while let Some(c) = rest.chars().next() {
        if c == '<' || !xml_char(c) {
            return None;
        }
        if c != '&' {
            out.push(if !spec && matches!(c, '\t' | '\n' | '\r') {
                ' '
            } else {
                c
            });
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let end = rest.find(';')?;
        let reference = &rest[1..end];
        let decoded = decode_reference(reference)?;
        out.push(decoded);
        rest = &rest[end + 1..];
    }
    Some(out.encode_utf16().collect())
}
fn decode_reference(reference: &str) -> Option<char> {
    let decoded = match reference {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => return decode_numeric_reference(reference),
    };
    Some(decoded)
}
fn decode_numeric_reference(reference: &str) -> Option<char> {
    let (digits, radix) = if let Some(hex) = reference.strip_prefix("#x") {
        (hex, 16)
    } else {
        (reference.strip_prefix('#')?, 10)
    };
    if digits.is_empty()
        || !digits.bytes().all(|b| match radix {
            16 => b.is_ascii_hexdigit(),
            _ => b.is_ascii_digit(),
        })
    {
        return None;
    }
    let decoded = char::from_u32(u32::from_str_radix(digits, radix).ok()?)?;
    if !xml_char(decoded) {
        return None;
    }
    Some(decoded)
}
#[cfg(test)]
pub(super) fn parse(units: &[u16]) -> Attributes {
    parse_with_mode(units, false)
}
#[cfg(test)]
pub(super) fn parse_with_mode(units: &[u16], spec: bool) -> Attributes {
    parse_with_profile(units, spec, spec, spec)
}
fn finish(attrs: Attributes, standard_order: bool) -> Attributes {
    if standard_order {
        attrs
    } else {
        blink_order::order(attrs)
    }
}
pub(super) fn parse_with_profile(
    units: &[u16],
    spec: bool,
    strict_terminator: bool,
    standard_order: bool,
) -> Attributes {
    let Ok(text) = String::from_utf16(units) else {
        return Vec::new();
    };
    let bytes = text.as_bytes();
    let mut at = 0;
    let mut attrs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    skip_space(bytes, &mut at);
    while at < bytes.len() {
        // DOM-DEVIATION:pi-attribute-trailing-markup: Chrome stops at a tag terminator.
        if bytes[at] == b'>' || bytes.get(at..at + 2) == Some(b"/>") {
            return if strict_terminator {
                Vec::new()
            } else {
                finish(attrs, standard_order)
            };
        }
        let Some(name) = parse_name(&text, &mut at) else {
            return Vec::new();
        };
        if !seen.insert(name.clone()) {
            return Vec::new();
        }
        let Some(value) = parse_value(&text, &mut at, spec) else {
            return Vec::new();
        };
        attrs.push((name, value));
        at += 1;
        if !attribute_boundary(bytes, at) {
            return Vec::new();
        }
        skip_space(bytes, &mut at);
    }
    finish(attrs, standard_order)
}
fn skip_space(bytes: &[u8], at: &mut usize) {
    while *at < bytes.len() && space(bytes[*at]) {
        *at += 1;
    }
}
fn attribute_boundary(bytes: &[u8], at: usize) -> bool {
    at == bytes.len()
        || space(bytes[at])
        || bytes[at] == b'>'
        || bytes.get(at..at + 2) == Some(b"/>")
}
fn parse_name(text: &str, at: &mut usize) -> Option<Vec<u16>> {
    let bytes = text.as_bytes();
    let start = *at;
    let first = text[*at..].chars().next().unwrap();
    if !name_start(first) {
        return None;
    }
    *at += first.len_utf8();
    while *at < bytes.len() {
        let c = text[*at..].chars().next().unwrap();
        if !name_char(c) {
            break;
        }
        *at += c.len_utf8();
    }
    let name: Vec<u16> = text[start..*at].encode_utf16().collect();
    Some(name)
}
fn parse_value(text: &str, at: &mut usize, spec: bool) -> Option<Vec<u16>> {
    let bytes = text.as_bytes();
    skip_space(bytes, at);
    if bytes.get(*at) != Some(&b'=') {
        return None;
    }
    *at += 1;
    skip_space(bytes, at);
    let Some(&quote @ (b'\'' | b'"')) = bytes.get(*at) else {
        return None;
    };
    *at += 1;
    let start = *at;
    while *at < bytes.len() && bytes[*at] != quote {
        *at += 1;
    }
    if *at == bytes.len() {
        return None;
    }
    decode_value(&text[start..*at], spec)
}
pub(super) fn serialize(attrs: &[(Vec<u16>, Vec<u16>)], xml: bool, spec: bool) -> Vec<u16> {
    let mut out = Vec::new();
    for (index, (name, value)) in attrs.iter().enumerate() {
        if index != 0 {
            out.push(u16::from(b' '));
        }
        out.extend_from_slice(name);
        out.extend([u16::from(b'='), u16::from(b'"')]);
        for &unit in value {
            match unit {
                0x09 if !spec && xml => out.extend("&#9;".encode_utf16()),
                0x0a if !spec && xml => out.extend("&#10;".encode_utf16()),
                0x0d if !spec && xml => out.extend("&#13;".encode_utf16()),
                0x00a0 if !spec && !xml => out.extend("&nbsp;".encode_utf16()),
                0x26 => out.extend("&amp;".encode_utf16()),
                0x3c => out.extend("&lt;".encode_utf16()),
                0x3e => out.extend("&gt;".encode_utf16()),
                0x22 => out.extend("&quot;".encode_utf16()),
                _ => out.push(unit),
            }
        }
        out.push(u16::from(b'"'));
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    #[test]
    fn eof_after_whitespace_or_a_complete_attribute_finishes_parsing() {
        for source in ["", " ", "\t\n\r"] {
            assert!(parse(&u(source)).is_empty());
        }
        for source in ["a='x'", "a='x' ", "a='x'\t\n\r"] {
            assert_eq!(parse(&u(source)), vec![(u("a"), u("x"))]);
        }
        // Truncated attributes remain invalid rather than accepting a prefix.
        for source in ["a", "a=", "a='", "a='x"] {
            assert!(parse(&u(source)).is_empty());
        }
        // Invalid UTF-16 is rejected before the cursor enters the UTF-8 loop.
        for suffix in [vec![0xd800], vec![0xdc00]] {
            let input = [u("a='x' "), suffix].concat();
            assert!(parse(&input).is_empty());
        }
        assert_eq!(parse(&u("é='😀'")), vec![(u("é"), u("😀"))]);
    }

    #[test]
    fn whitespace_and_malformed_references_follow_xml_rules() {
        assert_eq!(
            parse(&u("a \t= \n'x\ty\nz\r'")),
            vec![(u("a"), u("x y z "))]
        );
        for source in [
            "a='&#;'",
            "a='&#x;'",
            "a='&#xZZ;'",
            "a='&#-1;'",
            "a='unterminated",
        ] {
            assert!(parse(&u(source)).is_empty(), "{source}");
        }
        assert_eq!(
            serialize(&[(u("a"), u("one")), (u("b"), u("two"))], false, false),
            u("a=\"one\" b=\"two\"")
        );
    }

    #[test]
    fn parses_complete_xml_grammar_or_nothing() {
        assert_eq!(
            parse(&u("  a='&amp;&#x41;' x=\"&quot;\"  ")),
            vec![(u("a"), u("&A")), (u("x"), u("\""))]
        );
        for invalid in [
            "a=b",
            "a='x'a='y'",
            "a='1' a='2'",
            "a='&unknown;'",
            "a='&#0;'",
            "a='<x'",
            "a='1' junk",
        ] {
            assert!(parse(&u(invalid)).is_empty(), "{invalid}");
        }
    }
    #[test]
    fn parsed_attribute_order_matches_pinned_chrome() {
        let sources = [
            include_str!("pi_order_chrome158.json"),
            include_str!("pi_order_edge_chrome158.json"),
        ];
        for (source, count) in sources.into_iter().zip([140, 384]) {
            let control: serde_json::Value = serde_json::from_str(source).unwrap();
            assert_eq!(control["version"], "158.0.8127.88");
            assert_eq!(control["result"].as_array().unwrap().len(), count);
            for row in control["result"].as_array().unwrap() {
                let mut data = String::new();
                for (index, name) in row["input"].as_array().unwrap().iter().enumerate() {
                    if index != 0 {
                        data.push(' ');
                    }
                    data.push_str(name.as_str().unwrap());
                    data.push_str("=\"v\"");
                }
                let actual: Vec<String> = parse(&u(&data))
                    .into_iter()
                    .map(|(name, _)| String::from_utf16(&name).unwrap())
                    .collect();
                let expected: Vec<&str> = row["output"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|name| name.as_str().unwrap())
                    .collect();
                assert_eq!(actual, expected, "control {} {}", row["index"], row["mode"]);
            }
        }
    }

    #[test]
    fn chrome_ends_at_unquoted_tag_terminator() {
        assert_eq!(parse(&u("a=\"p\">ignored")), vec![(u("a"), u("p"))]);
        assert_eq!(parse(&u("a=\"p\"/>ignored")), vec![(u("a"), u("p"))]);
        assert_eq!(
            parse(&u("a=\">\" b=\"z\"")),
            vec![(u("a"), u(">")), (u("b"), u("z"))]
        );
        assert_eq!(parse(&u("a=\"p\" / >")), []);
        let mut tail = u("a=\"p\">");
        tail.push(0xd800);
        assert_eq!(parse(&tail), []);
    }

    #[test]
    fn cache_tracks_same_value_writes_and_storage() {
        let mut tree = super::super::Tree::parse("<body></body>");
        let pi = tree.create_processing_instruction("t", "");
        let original = tree.storage_stats().payload_bytes;
        let entries = vec![(u("a"), vec![0])];
        assert!(tree.set_processing_instruction_attribute_cache(pi, entries.clone()));
        assert!(tree.storage_stats().payload_bytes > original);
        assert_eq!(tree.processing_instruction_attributes(pi), Some(entries));
        tree.set_text_content_utf16(pi, &u("a=\"\0\""));
        assert_eq!(tree.processing_instruction_attributes(pi), Some(Vec::new()));
        assert!(tree.set_processing_instruction_attribute_cache(pi, vec![(u("a"), vec![0])]));
        tree.set_node_value(pi, "a=\"\0\"");
        assert_eq!(tree.processing_instruction_attributes(pi), Some(Vec::new()));
    }

    #[test]
    fn validates_names_and_serializes_utf16_without_loss() {
        assert_eq!(
            serialize(&[(u("a"), vec![38, 60, 62, 34, 0xd800])], false, false),
            [u("a=\"&amp;&lt;&gt;&quot;"), vec![0xd800, 34]].concat()
        );
    }
    #[test]
    fn spec_preserves_literal_whitespace_and_uses_only_dom_escapes() {
        let attrs = vec![(u("a"), u("\t\n\r &<>\""))];
        for xml in [false, true] {
            assert_eq!(
                serialize(&attrs, xml, true),
                u("a=\"\t\n\r &amp;&lt;&gt;&quot;\"")
            );
        }
        assert_eq!(
            parse_with_mode(&u("a=\"x\ty\nz\r\""), true),
            vec![(u("a"), u("x\ty\nz\r"))]
        );
        let mut tree = super::super::Tree::parse("<body>");
        assert_eq!(
            tree.serialize_processing_instruction_attributes_for_mode(&attrs, false),
            serialize(&attrs, false, false)
        );
        assert_eq!(
            super::super::Tree::serialize_processing_instruction_attributes(&attrs, true),
            serialize(&attrs, true, false)
        );
        tree.set_dom_conformance(super::super::DomConformance::Spec);
        assert_eq!(
            tree.serialize_processing_instruction_attributes_for_mode(&attrs, false),
            serialize(&attrs, false, true)
        );
    }
}
