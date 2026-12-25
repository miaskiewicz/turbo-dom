//! XML document and fragment parsing shared by browser and npm runtimes.
use crate::rtdom::{Handle, Tree};
use std::fmt::Write as _;
use xml::common::Position;
use xml::name::OwnedName;
use xml::namespace::Namespace as XmlNamespace;
use xml::reader::{DoctypeRef, ParserConfig, XmlEvent};

const XHTML_NAMESPACE: &str = "http://www.w3.org/1999/xhtml";
const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns/";
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";
const PARSERERROR_STYLE: &str = "display: block; white-space: pre; border: 2px solid #c77; padding: 0 1em 0 1em; margin: 1em; background-color: #fdd; color: black";
fn units(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

/// A parsed XML document: its tree and, when the source had one, the XML declaration
/// `XMLSerializer` writes back (Chrome keeps the encoding and standalone pseudo-attributes
/// and always writes version 1.0).
pub struct ParsedXml {
    pub tree: Tree,
    pub declaration: Option<String>,
    /// False when a well-formedness error stopped the parse (the tree holds Chrome's
    /// `<parsererror>`).
    pub well_formed: bool,
}

/// The namespace a fragment parse binds an unbound prefix to; Chrome's fragment parser
/// accepts `<z:a/>` as a no-namespace element whose local name is `z:a`.
const UNBOUND_NAMESPACE: &str = "urn:turbo-dom:unbound-prefix";

type DefaultAttribute<'n, 'a> = (Option<&'n str>, &'a str, String);

struct Builder<'a, 't> {
    tree: &'t mut Tree,
    tags: StartTags<'a>,
    open: Vec<Handle>,
    pending: Option<(Handle, String)>,
}

impl<'a> Builder<'a, '_> {
    fn parent(&self) -> Handle {
        // invariant: the document stays at the bottom of the open-element stack (xml-rs
        // never ends more elements than it started)
        *self.open.last().unwrap()
    }
    fn append(&mut self, node: Handle) {
        let parent = self.parent();
        self.tree.append_child(parent, node);
    }
    /// The pending character run receives its data now that another event arrived.
    fn flush(&mut self) {
        if let Some((node, data)) = self.pending.take() {
            self.tree.set_text_content_utf16(node, &units(&data));
        }
    }
    fn text(&mut self, data: String) {
        let node = self.tree.create_text_node("");
        self.append(node);
        self.pending = Some((node, data));
    }
    fn doctype(&mut self, ids: Option<DoctypeRef<'_>>) {
        // invariant: xml-rs records the DOCTYPE ids before it emits the Doctype event
        let ids = ids.unwrap();
        let node = self.tree.create_document_type(
            ids.name(),
            ids.public_id().unwrap_or_default(),
            ids.system_id().unwrap_or_default(),
        );
        self.append(node);
    }
    fn start(
        &mut self,
        name: &OwnedName,
        attributes: Vec<xml::attribute::OwnedAttribute>,
        namespace: &XmlNamespace,
    ) -> Result<(), String> {
        let mut declared = self.tags.next_declarations(&qualified(name));
        // specified values (their entities expanded once by xml-rs) share the budget
        let specified = attributes.iter().map(|a| a.value.len()).sum();
        self.tags.charge(specified)?;
        let defaults = self.defaults(&qualified(name), &attributes, namespace)?;
        let element = if name.namespace.as_deref() == Some(UNBOUND_NAMESPACE) {
            self.tree.create_element_ns_units(
                &units(&qualified(name)),
                crate::rtdom::tree::Namespace::Other,
            )
        } else {
            self.tree.create_element_namespace_units(
                name.namespace.as_deref().map(units).as_deref(),
                &units(&qualified(name)),
            )
        };
        let xmlns = units(XMLNS_NAMESPACE);
        declared.sort_unstable();
        for prefix in declared {
            let qualified = if prefix.is_empty() {
                "xmlns".to_owned()
            } else {
                format!("xmlns:{prefix}")
            };
            let value = namespace.get(prefix).unwrap_or_default();
            self.tree.set_attribute_ns_units(
                element,
                Some(&xmlns),
                &units(&qualified),
                &units(value),
            );
        }
        for attribute in attributes {
            if attribute.name.namespace.as_deref() == Some(UNBOUND_NAMESPACE) {
                let name = units(&qualified(&attribute.name));
                self.tree
                    .set_attribute_units(element, &name, &units(&attribute.value));
                continue;
            }
            self.tree.set_attribute_ns_units(
                element,
                attribute.name.namespace.as_deref().map(units).as_deref(),
                &units(&qualified(&attribute.name)),
                &units(&attribute.value),
            );
        }
        for (namespace, qualified, value) in defaults {
            self.tree.set_attribute_ns_units(
                element,
                namespace.map(units).as_deref(),
                &units(qualified),
                &units(&value),
            );
        }
        self.append(element);
        self.open.push(element);
        Ok(())
    }
    /// The internal subset's ATTLIST defaults `name` takes (turbo-dom#261): each declared
    /// default the element does not specify, in declaration order, with its namespace
    /// and its value's references expanded. An unbound prefix is Chrome's error.
    fn defaults<'n>(
        &self,
        name: &str,
        attributes: &[xml::attribute::OwnedAttribute],
        namespace: &'n XmlNamespace,
    ) -> Result<Vec<DefaultAttribute<'n, 'a>>, String> {
        let mut defaults = Vec::new();
        for &(attribute, value) in self.tags.defaults.get(name).into_iter().flatten() {
            let specified = attributes
                .iter()
                .any(|specified| qualified(&specified.name) == attribute);
            if specified {
                continue;
            }
            let namespace = match attribute.split_once(':') {
                Some(("xml", _)) => Some(XML_NAMESPACE),
                Some((prefix, _)) => Some(
                    namespace
                        .get(prefix)
                        .ok_or_else(|| format!("Attribute {attribute} prefix is unbound"))?,
                ),
                None => None,
            };
            defaults.push((namespace, attribute, self.tags.expand(value)?));
        }
        Ok(defaults)
    }
    fn event<R: std::io::Read>(
        &mut self,
        event: XmlEvent,
        reader: &xml::EventReader<R>,
    ) -> Result<(), xml::reader::Error> {
        match event {
            XmlEvent::Doctype { .. } => self.doctype(reader.doctype_ids()),
            XmlEvent::StartElement {
                name,
                attributes,
                namespace,
            } => {
                return self
                    .start(&name, attributes, &namespace)
                    .map_err(|message| {
                        // Chrome reports a default's error at the tag's closing `/` or `>`
                        let position = self.tags.tag_end().unwrap_or_else(|| reader.position());
                        xml::reader::Error::from((&position, message))
                    });
            }
            XmlEvent::EndElement { .. } => {
                self.open.pop();
            }
            XmlEvent::CData(data) => {
                let node = self.tree.create_cdata_section_utf16(&units(&data));
                self.append(node);
            }
            XmlEvent::Comment(data) => {
                let node = self.tree.create_comment_utf16(&units(&data));
                self.append(node);
            }
            XmlEvent::ProcessingInstruction { name, data } => {
                let data = data.unwrap_or_default();
                let node = self
                    .tree
                    .create_processing_instruction_units(&units(&name), &units(data.trim_start()));
                self.append(node);
            }
            // whitespace_to_characters folds Whitespace into the character run
            XmlEvent::Characters(data) | XmlEvent::Whitespace(data) => self.text(data),
            // StartDocument carries nothing the tree keeps (the declaration is read from
            // the source); EndDocument stops the loop before it gets here.
            XmlEvent::StartDocument { .. } | XmlEvent::EndDocument => {}
        }
        Ok(())
    }
}

fn qualified(name: &OwnedName) -> String {
    match &name.prefix {
        Some(prefix) => format!("{prefix}:{}", name.local_name),
        None => name.local_name.clone(),
    }
}

/// The source's start tags in order, for the namespace declarations xml-rs folds into
/// its scope map (Chrome keeps each element's own `xmlns` attributes). The source up to
/// a start-element event is well-formed, so a light scan finds the tags. An internal
/// entity's reference is followed into its replacement text, which xml-rs reparses, so
/// the elements an entity spells take their own tags (and declarations) in order.
struct StartTags<'a> {
    source: &'a str,
    rest: &'a str,
    /// The text after each entity reference being expanded, innermost last.
    outer: Vec<&'a str>,
    /// The internal DTD subset's general entities with a literal replacement text.
    entities: std::collections::HashMap<&'a str, &'a str>,
    /// The internal subset's ATTLIST defaults per element name, in declaration order:
    /// attributes, and namespace declarations (`xmlns`, `xmlns:p`) apart.
    defaults: std::collections::HashMap<&'a str, Vec<(&'a str, &'a str)>>,
    namespace_defaults: std::collections::HashMap<&'a str, Vec<(&'a str, &'a str)>>,
    /// How deep the scan follows entity references (0: not at all).
    entity_depth: usize,
    /// Bytes ATTLIST defaults may still expand to ([`EXPANSION_ALLOWANCE`]).
    budget: std::cell::Cell<usize>,
    /// The attribute values (quotes included) of the start tags scanned so far.
    values: Vec<&'a str>,
}

/// Entity references followed at once: xml-rs stops a reparse deeper than 10 (as Chrome
/// 156 does, "Entity too big"), so the scan never needs more.
const ENTITY_SCAN_DEPTH: usize = 10;

/// What all of a document's expanded ATTLIST defaults may add up to: 10x the source plus
/// xml-rs's `max_entity_expansion_length` (1 MB). A default inserts each entity's
/// replacement text once, so it cannot grow exponentially, but one large entity
/// referenced many times (per element) still multiplies; past the budget the parse stops
/// with "Entity too big" (Chrome 156 builds such documents).
const EXPANSION_ALLOWANCE: usize = 1_000_000;

/// The expansion budget of `source`: what its attribute values (specified, #268, and
/// ATTLIST defaults) may add up to.
fn expansion_budget(source: &str) -> usize {
    source
        .len()
        .saturating_mul(10)
        .saturating_add(EXPANSION_ALLOWANCE)
}

impl<'a> StartTags<'a> {
    fn new(source: &'a str) -> Self {
        StartTags {
            source,
            rest: source,
            outer: Vec::new(),
            entities: std::collections::HashMap::new(),
            defaults: std::collections::HashMap::new(),
            namespace_defaults: std::collections::HashMap::new(),
            entity_depth: ENTITY_SCAN_DEPTH,
            budget: std::cell::Cell::new(expansion_budget(source)),
            values: Vec::new(),
        }
    }
    /// Skip past `end`, or to the end of the current text.
    fn skip(&mut self, end: &str) {
        self.rest = self
            .rest
            .find(end)
            .map_or("", |index| &self.rest[index + end.len()..]);
    }
    /// Skip past the first of `stops` outside a quoted literal and return it (None at
    /// the end of the current text).
    fn skip_quoted(&mut self, stops: &[char]) -> Option<char> {
        let mut quote = None;
        for (index, c) in self.rest.char_indices() {
            match quote {
                Some(open) if c == open => quote = None,
                None if c == '"' || c == '\'' => quote = Some(c),
                None if stops.contains(&c) => {
                    self.rest = &self.rest[index + 1..];
                    return Some(c);
                }
                Some(_) | None => {}
            }
        }
        self.rest = "";
        None
    }
    /// The next start tag's name and the prefixes it declares (`""` for `xmlns`).
    fn next_tag(&mut self) -> Option<(&'a str, Vec<&'a str>)> {
        loop {
            let Some(index) = self.rest.find(['<', '&']) else {
                self.rest = self.outer.pop()?;
                continue;
            };
            let reference = self.rest.as_bytes()[index] == b'&';
            self.rest = &self.rest[index + 1..];
            let markup = self.rest;
            if reference {
                self.reference();
            } else if markup.starts_with("!--") {
                self.skip("-->");
            } else if markup.starts_with("![CDATA[") {
                self.skip("]]>");
            } else if markup.starts_with('?') {
                self.skip("?>");
            } else if markup.starts_with("!DOCTYPE") {
                self.doctype();
            } else if markup.starts_with('/') {
                self.skip(">");
            } else {
                return Some(self.attributes());
            }
        }
    }
    /// After `&`: continue in a declared entity's replacement text and then after the
    /// reference (character and predefined references spell no markup).
    fn reference(&mut self) {
        let Some(end) = self.rest.find(';') else {
            return;
        };
        let after = &self.rest[end + 1..];
        match self.entities.get(&self.rest[..end]) {
            Some(&text) if self.outer.len() < self.entity_depth => {
                self.outer.push(after);
                self.rest = text;
            }
            _ => self.rest = after,
        }
    }
    /// After `<`: skip `!DOCTYPE …>`, recording the internal subset's entities. A `]` or
    /// `>` in a quoted literal, a comment or a processing instruction does not end it.
    fn doctype(&mut self) {
        if self.skip_quoted(&['[', '>']) != Some('[') {
            return;
        }
        loop {
            self.rest = self.rest.trim_start();
            let markup = self.rest;
            if markup.is_empty() {
                return;
            }
            if markup.starts_with(']') {
                self.skip(">");
                return;
            }
            self.doctype_declaration(markup);
        }
    }
    fn doctype_declaration(&mut self, markup: &'a str) {
        if markup.starts_with("<!--") {
            self.skip("-->");
        } else if markup.starts_with("<?") {
            self.skip("?>");
        } else if let Some(declaration) = markup.strip_prefix("<!ENTITY") {
            self.rest = declaration;
            self.entity();
        } else if let Some(declaration) = markup.strip_prefix("<!ATTLIST") {
            self.rest = declaration;
            self.attlist();
        } else if markup.starts_with('%') {
            self.skip(";");
        } else {
            self.skip_quoted(&['>']);
        }
    }
    /// After `<!ENTITY`: record a general entity's literal replacement text (the first
    /// declaration of a name binds it), then skip the rest of the declaration.
    fn entity(&mut self) {
        let declaration = self.rest.trim_start();
        let (name, value) =
            declaration.split_at(declaration.find(char::is_whitespace).unwrap_or(0));
        let value = value.trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        if let (Some(quote), false) = (quote, name == "%") {
            if let Some(close) = value[1..].find(quote) {
                self.entities.entry(name).or_insert(&value[1..=close]);
            }
        }
        self.rest = declaration;
        self.skip_quoted(&['>']);
    }
    /// Where the last scanned start tag closes (its `/` or `>`), when it is in the
    /// source rather than an entity's replacement text.
    fn tag_end(&self) -> Option<xml::common::TextPosition> {
        if !self.outer.is_empty() {
            return None;
        }
        Some(text_position(
            &self.source[..self.source.len() - self.rest.len()],
        ))
    }
    /// The next ATTLIST token: a quoted literal (its content, `true`), a parenthesized
    /// enumeration or a name. None at the declaration's `>`.
    fn token(&mut self) -> Option<(&'a str, bool)> {
        self.rest = self.rest.trim_start();
        let rest = self.rest;
        let first = rest.chars().next().filter(|&c| c != '>')?;
        let (token, end, quoted) = if first == '"' || first == '\'' {
            let close = rest[1..].find(first).map_or(rest.len(), |index| index + 1);
            (&rest[1..close], close + 1, true)
        } else if first == '(' {
            let close = rest.find(')').map_or(rest.len(), |index| index + 1);
            (&rest[..close], close, false)
        } else {
            let close = rest
                .find(|c: char| c.is_whitespace() || c == '>')
                .unwrap_or(rest.len());
            (&rest[..close], close, false)
        };
        self.rest = &rest[end.min(rest.len())..];
        Some((token, quoted))
    }
    /// After `<!ATTLIST`: record each attribute definition's default value (none for
    /// `#REQUIRED` / `#IMPLIED`); the first definition of an attribute binds it.
    fn attlist(&mut self) {
        let element = self.token().map_or("", |(name, _)| name);
        while let Some((attribute, _)) = self.token() {
            let kind = self.token();
            if kind.is_some_and(|(kind, _)| kind == "NOTATION") {
                self.token();
            }
            let mut default = self.token();
            if default.is_some_and(|(token, quoted)| !quoted && token == "#FIXED") {
                default = self.token();
            }
            let Some((value, true)) = default else {
                continue;
            };
            let defaults = if attribute == "xmlns" || attribute.starts_with("xmlns:") {
                &mut self.namespace_defaults
            } else {
                &mut self.defaults
            };
            let defaults = defaults.entry(element).or_default();
            if defaults.iter().all(|&(name, _)| name != attribute) {
                defaults.push((attribute, value));
            }
        }
        self.skip(">");
    }
    /// An attribute default's normalized value (Chrome 156): its own references expanded
    /// and literal tab / line feed / carriage return as spaces; a declared entity's
    /// replacement text goes in once, verbatim (character references decoded, other
    /// references and whitespace kept as written). "Entity too big" past the budget.
    fn expand(&self, value: &str) -> Result<String, String> {
        let mut out = String::new();
        let mut rest = value;
        while let Some(index) = rest.find('&') {
            push_normalized(&mut out, &rest[..index]);
            let after = &rest[index + 1..];
            let end = after.find(';').unwrap_or(after.len());
            let name = &after[..end];
            match self.entities.get(name) {
                Some(text) => replacement_text(&mut out, text),
                None => out.extend(character_reference(name)),
            }
            rest = &after[(end + 1).min(after.len())..];
        }
        push_normalized(&mut out, rest);
        self.charge(out.len())?;
        Ok(out)
    }
    /// Spend `bytes` of the expansion budget; "Entity too big" past it.
    fn charge(&self, bytes: usize) -> Result<(), String> {
        let left = self.budget.get().checked_sub(bytes);
        self.budget.set(left.unwrap_or(0));
        left.map(|_| ()).ok_or_else(|| "Entity too big".to_owned())
    }
    fn attributes(&mut self) -> (&'a str, Vec<&'a str>) {
        let end = self
            .rest
            .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .unwrap_or(self.rest.len());
        let name = &self.rest[..end];
        let mut prefixes = Vec::new();
        let mut rest = &self.rest[end..];
        loop {
            rest = rest.trim_start();
            let (Some(equals), false) = (rest.find('='), rest.starts_with(['/', '>'])) else {
                self.rest = rest;
                return (name, prefixes);
            };
            let attribute = rest[..equals].trim_end();
            let value = rest[equals + 1..].trim_start();
            let quote = value.chars().next().unwrap_or('"');
            let close = value[1..]
                .find(quote)
                .map_or(value.len(), |index| index + 2);
            self.values.push(&value[..close]);
            if attribute == "xmlns" {
                prefixes.push("");
            } else if let Some(prefix) = attribute.strip_prefix("xmlns:") {
                prefixes.push(prefix);
            }
            rest = &value[close..];
        }
    }
    /// The prefixes the next start tag declares, when it is the element xml-rs reported
    /// (an entity's replacement text can hold elements the source does not spell).
    fn next_declarations(&mut self, qualified: &str) -> Vec<&'a str> {
        self.next_tag()
            .filter(|(name, _)| *name == qualified)
            .map(|(_, prefixes)| prefixes)
            .unwrap_or_default()
    }
}

/// `text` with literal tab / line feed / carriage return as spaces.
fn push_normalized(out: &mut String, text: &str) {
    out.extend(text.chars().map(|c| {
        if matches!(c, '\t' | '\n' | '\r') {
            ' '
        } else {
            c
        }
    }));
}

/// An entity's replacement text: its character references decoded (as declaring the
/// entity does), every other reference kept as written.
fn replacement_text(out: &mut String, text: &str) {
    let mut rest = text;
    while let Some(index) = rest.find("&#") {
        out.push_str(&rest[..index]);
        let after = &rest[index + 1..];
        let decoded = after
            .find(';')
            .and_then(|end| Some((character_reference(&after[..end])?, end)));
        if let Some((c, end)) = decoded {
            out.push(c);
            rest = &after[end + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
}

/// A predefined (`lt`, `gt`, `amp`, `apos`, `quot`) or character (`#N`, `#xN`)
/// reference's character; None for any other name.
fn character_reference(name: &str) -> Option<char> {
    match name {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "apos" => Some('\''),
        "quot" => Some('"'),
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix('x') {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

/// `<?xml version="1.0"[ encoding="…"][ standalone="yes|no"]?>` when the source starts
/// with an XML declaration (Chrome writes version 1.0 whatever was declared).
fn declaration(source: &str, standalone: Option<bool>) -> Option<String> {
    let rest = source.strip_prefix("<?xml")?;
    if !rest.starts_with([' ', '\t', '\n', '\r']) {
        return None;
    }
    let head = &rest[..rest.find("?>")?];
    let mut text = String::from("<?xml version=\"1.0\"");
    if let Some(encoding) = pseudo_attribute(head, "encoding") {
        let _ = write!(text, " encoding=\"{encoding}\"");
    }
    match standalone {
        Some(true) => text.push_str(" standalone=\"yes\""),
        Some(false) => text.push_str(" standalone=\"no\""),
        None => {}
    }
    text.push_str("?>");
    Some(text)
}

fn pseudo_attribute<'s>(head: &'s str, name: &str) -> Option<&'s str> {
    let after = head[head.find(name)? + name.len()..]
        .trim_start()
        .strip_prefix('=')?
        .trim_start();
    let quote = after.chars().next()?;
    let value = &after[quote.len_utf8()..];
    Some(&value[..value.find(quote)?])
}

fn xhtml_element(tree: &mut Tree, name: &str) -> Handle {
    tree.create_element_namespace_units(Some(&units(XHTML_NAMESPACE)), &units(name))
}

fn styled_text(tree: &mut Tree, name: &str, style: Option<&str>, text: &str) -> Handle {
    let element = xhtml_element(tree, name);
    if let Some(style) = style {
        tree.set_attribute_ns_units(element, None, &units("style"), &units(style));
    }
    let text = tree.create_text_node_utf16(&units(text));
    tree.append_child(element, text);
    element
}

/// Chrome's `<parsererror>` for the first well-formedness error.
fn report(tree: &mut Tree, error: &xml::reader::Error) {
    let position = error.position();
    // Display is "row:column message"
    let text = error.to_string();
    let message = text.split_once(' ').map_or("", |(_, message)| message);
    let parsererror = xhtml_element(tree, "parsererror");
    tree.set_attribute_ns_units(
        parsererror,
        None,
        &units("style"),
        &units(PARSERERROR_STYLE),
    );
    let line = format!(
        "error on line {} at column {}: {message}",
        position.row + 1,
        position.column + 1
    );
    for (name, style, text) in [
        ("h3", None, "This page contains the following errors:"),
        (
            "div",
            Some("font-family:monospace;font-size:12px"),
            line.as_str(),
        ),
        (
            "h3",
            None,
            "Below is a rendering of the page up to the first error.",
        ),
    ] {
        let child = styled_text(tree, name, style, text);
        tree.append_child(parsererror, child);
    }
    let root = tree.root();
    if let Some(element) = tree
        .children(root)
        .into_iter()
        .find(|&child| tree.node_type_id(child) == 1)
    {
        let first = tree.children(element).first().copied();
        tree.insert_before(element, parsererror, first);
    } else {
        let html = xhtml_element(tree, "html");
        let body = xhtml_element(tree, "body");
        tree.append_child(body, parsererror);
        tree.append_child(html, body);
        tree.append_child(root, html);
    }
}

fn reader_config() -> ParserConfig {
    ParserConfig::new()
        .ignore_comments(false)
        .whitespace_to_characters(true)
        .cdata_to_characters(false)
        .coalesce_characters(true)
        .ignore_end_of_stream(true)
        .allow_multiple_root_elements(false)
        .override_encoding(Some(xml::Encoding::Utf8))
        .ignore_invalid_encoding_declarations(true)
}

/// Build `source`'s nodes under `parent`, recording the XML declaration to keep (also
/// when a later well-formedness error stops the parse).
fn build(
    tree: &mut Tree,
    parent: Handle,
    source: &str,
    parsed_declaration: &mut Option<String>,
) -> Result<(), xml::reader::Error> {
    let mut reader = reader_config().create_reader(source.as_bytes());
    let mut builder = Builder {
        tree,
        tags: StartTags::new(source),
        open: vec![parent],
        pending: None,
    };
    loop {
        let event = reader.next()?;
        builder.flush();
        match event {
            XmlEvent::EndDocument => return Ok(()),
            XmlEvent::StartDocument { standalone, .. } => {
                *parsed_declaration = declaration(source, standalone);
            }
            event => builder.event(event, &reader)?,
        }
    }
}

/// The (zero-based) row and character column where `before` ends.
fn text_position(before: &str) -> xml::common::TextPosition {
    let line = before
        .rfind('\n')
        .map_or(before, |index| &before[index + 1..]);
    xml::common::TextPosition {
        row: before.matches('\n').count() as u64,
        column: line.chars().count() as u64,
    }
}

/// Bound every specified attribute value before xml-rs builds it (#268): xml-rs inserts
/// each entity's replacement text once, but checks its own length limit only between
/// literal characters, so `&e;&e;…` would build the whole value first. Each value spelled
/// in the source or an entity's literal is charged its expanded length (an upper bound)
/// against the budget; "Entity too big" at the value past it. The elements an entity
/// repeats are charged again as xml-rs builds them ([`Builder::start`]).
fn spelled_values_fit(source: &str) -> Result<(), xml::reader::Error> {
    let mut scan = StartTags::new(source);
    scan.entity_depth = 0;
    while scan.next_tag().is_some() {}
    let mut values = std::mem::take(&mut scan.values);
    for &text in scan.entities.values() {
        let mut tags = StartTags::new(text);
        tags.entity_depth = 0;
        while tags.next_tag().is_some() {}
        values.append(&mut tags.values);
    }
    for value in values {
        let expanded = expanded_length(value, &scan.entities);
        scan.charge(expanded).map_err(|message| {
            let offset = value.as_ptr() as usize - source.as_ptr() as usize;
            xml::reader::Error::from((&text_position(&source[..offset]), message))
        })?;
    }
    Ok(())
}

/// `value`'s length with each declared entity's replacement text in place of its
/// reference (other references count as written, at least their character's length).
fn expanded_length(value: &str, entities: &std::collections::HashMap<&str, &str>) -> usize {
    let mut length = 0;
    let mut rest = value;
    while let Some(index) = rest.find('&') {
        let after = &rest[index + 1..];
        let end = after.find(';').unwrap_or(after.len());
        length += index
            + entities
                .get(&after[..end])
                .map_or(end + 2, |text| text.len());
        rest = &after[(end + 1).min(after.len())..];
    }
    length + rest.len()
}

/// An insertion [`with_namespace_defaults`] made: row, column (in the original source)
/// and length in characters.
type Insertion = (u64, u64, u64);

/// [`with_namespace_defaults`]' rewritten source and its insertions.
type Rewrite = Option<(String, Vec<Insertion>)>;

/// The source with the ATTLIST-defaulted namespace declarations each start tag does not
/// spell written into the tag, so xml-rs binds them while it reads the tag (Chrome binds
/// defaulted declarations like specified ones), and the insertions made. None when the
/// internal subset defaults no namespace declaration; "Entity too big" (at the tag that
/// spent it) when the defaults exceed the expansion budget.
fn with_namespace_defaults(source: &str) -> Result<Rewrite, xml::reader::Error> {
    // The scans follow no entity reference: each start tag is written into where it is
    // spelled, the source or an entity's literal value. A default's value expands each
    // entity once (`StartTags::expand`) within the budget, so nothing here amplifies.
    let mut scan = StartTags::new(source);
    scan.entity_depth = 0;
    while scan.next_tag().is_some() {}
    if scan.namespace_defaults.is_empty() {
        return Ok(None);
    }
    let mut inserted = Vec::new();
    let too_big = |(offset, message): (usize, String)| {
        xml::reader::Error::from((&text_position(&source[..offset]), message))
    };
    declarations_in(source, 0, '"', &scan, &mut inserted).map_err(too_big)?;
    for &value in scan.entities.values() {
        let offset = value.as_ptr() as usize - source.as_ptr() as usize;
        // the literal's own delimiter cannot appear in what is written into it
        let quote = if source[..offset].ends_with('"') {
            '\''
        } else {
            '"'
        };
        declarations_in(value, offset, quote, &scan, &mut inserted).map_err(too_big)?;
    }
    inserted.sort_by_key(|&(offset, _)| offset);
    let mut out = String::new();
    let mut copied = 0;
    let mut insertions = Vec::new();
    for (offset, text) in inserted {
        let position = text_position(&source[..offset]);
        out.push_str(&source[copied..offset]);
        out.push_str(&text);
        copied = offset;
        insertions.push((position.row, position.column, text.chars().count() as u64));
    }
    out.push_str(&source[copied..]);
    Ok(Some((out, insertions)))
}

/// The defaulted namespace declarations (from `scan`'s internal subset) each start tag
/// spelled in `text` lacks, as (offset in the source, text to insert) pairs; `text`
/// starts at `base` in the source and the values are delimited by `quote`. A value past
/// the expansion budget is its error at the tag's end offset.
fn declarations_in(
    text: &str,
    base: usize,
    quote: char,
    scan: &StartTags<'_>,
    out: &mut Vec<(usize, String)>,
) -> Result<(), (usize, String)> {
    let mut tags = StartTags::new(text);
    tags.entity_depth = 0;
    while let Some((name, declared)) = tags.next_tag() {
        let Some(defaults) = scan.namespace_defaults.get(name) else {
            continue;
        };
        let offset = base + text.len() - tags.rest.len();
        let mut inserted = String::new();
        for &(attribute, value) in defaults {
            if !declared.contains(&attribute.strip_prefix("xmlns:").unwrap_or("")) {
                let value = scan.expand(value).map_err(|message| (offset, message))?;
                let mut escaped = String::new();
                escape(&mut escaped, &value, true);
                let escaped = escaped.replace('\'', "&apos;");
                let _ = write!(inserted, " {attribute}={quote}{escaped}{quote}");
            }
        }
        out.push((offset, inserted));
    }
    Ok(())
}

/// `error` at its position in the source before [`with_namespace_defaults`] (a position
/// inside an inserted declaration maps to the tag's end, where it was inserted).
fn unshift(error: &xml::reader::Error, insertions: &[Insertion]) -> xml::reader::Error {
    let mut position = error.position();
    let mut shift = 0;
    for &(_, column, length) in insertions.iter().filter(|(row, ..)| *row == position.row) {
        if position.column < column + shift {
            break;
        }
        shift += length.min(position.column - column - shift);
    }
    position.column -= shift;
    let text = error.to_string();
    let message = text.split_once(' ').map_or("", |(_, message)| message);
    xml::reader::Error::from((&position, message.to_owned()))
}

/// Parse an XML document into a fresh tree (no browsing context).
#[must_use]
pub fn parse(source: &str) -> ParsedXml {
    // A no-quirks document (XML documents report CSS1Compat) without children.
    let mut tree = Tree::empty_xml_document();
    let root = tree.root();
    let mut declaration = None;
    let mut well_formed = true;
    let rewritten = spelled_values_fit(source).and_then(|()| with_namespace_defaults(source));
    let built = match rewritten {
        // a default past the expansion budget stops the parse before any node
        Err(error) => Err(error),
        Ok(None) => build(&mut tree, root, source, &mut declaration),
        Ok(Some((text, insertions))) => build(&mut tree, root, &text, &mut declaration)
            .map_err(|error| unshift(&error, &insertions)),
    };
    if let Err(error) = built {
        report(&mut tree, &error);
        well_formed = false;
    }
    ParsedXml {
        tree,
        declaration,
        well_formed,
    }
}

/// The prefix bindings in scope at `element` (its ancestors' and its own `xmlns`
/// attributes, and each element's own prefix), outermost first.
fn scope_at(tree: &Tree, element: Handle) -> Vec<(String, String)> {
    let mut chain = vec![element];
    while let Some(parent) = tree.parent(*chain.last().unwrap()) {
        chain.push(parent);
    }
    let mut bindings = Vec::new();
    for node in chain
        .into_iter()
        .rev()
        .filter(|&node| tree.node_type_id(node) == 1)
    {
        if let Some(namespace) = tree.namespace_uri(node) {
            let prefix = tree.prefix(node).unwrap_or_default();
            bindings.push((prefix.to_owned(), namespace.to_owned()));
        }
        for attribute in tree.attributes_units(node) {
            if attribute.namespace.as_deref() == Some(units(XMLNS_NAMESPACE).as_slice()) {
                let prefix = if attribute.prefix.is_some() {
                    String::from_utf16_lossy(&attribute.local_name)
                } else {
                    String::new()
                };
                bindings.push((prefix, String::from_utf16_lossy(&attribute.value)));
            }
        }
    }
    // The nearest declaration wins when nested elements rebind a prefix.
    let mut seen = std::collections::HashSet::new();
    bindings.reverse();
    bindings.retain(|(prefix, _)| seen.insert(prefix.clone()));
    bindings.reverse();
    bindings
}

/// The prefix an "Element p:x prefix is unbound" / "Attribute p:x prefix is unbound"
/// error names.
fn unbound_prefix(error: &xml::reader::Error) -> Option<String> {
    let text = error.to_string();
    let name = text
        .strip_suffix(" prefix is unbound")?
        .rsplit(' ')
        .next()?;
    Some(name.split(':').next()?.to_owned())
}

/// Parse `markup` as an XML fragment in `context`'s namespace scope (the innerHTML /
/// outerHTML setters of an XML document). None when the markup is not well-formed.
pub fn parse_fragment(tree: &mut Tree, context: Handle, markup: &str) -> Option<Vec<Handle>> {
    let mut bindings = scope_at(tree, context);
    let mut unbound = Vec::new();
    loop {
        let mut wrapper = String::from("<turbo-fragment");
        for (prefix, namespace) in bindings
            .iter()
            .map(|(p, n)| (p, n.as_str()))
            .chain(unbound.iter().map(|prefix| (prefix, UNBOUND_NAMESPACE)))
        {
            let mut value = String::new();
            escape(&mut value, namespace, true);
            if prefix.is_empty() {
                let _ = write!(wrapper, " xmlns=\"{value}\"");
            } else if prefix != "xml" {
                let _ = write!(wrapper, " xmlns:{prefix}=\"{value}\"");
            }
        }
        wrapper.push('>');
        wrapper.push_str(markup);
        wrapper.push_str("</turbo-fragment>");
        let fragment = tree.create_document_fragment();
        match build(tree, fragment, &wrapper, &mut None) {
            Ok(()) => {
                // invariant: a well-formed wrapper document has exactly its one element
                let element = tree.children(fragment)[0];
                return Some(tree.children(element));
            }
            Err(error) => {
                let prefix = unbound_prefix(&error).filter(|prefix| !unbound.contains(prefix))?;
                unbound.push(prefix);
                bindings.retain(|(bound, _)| !unbound.contains(bound));
            }
        }
    }
}

fn escape(out: &mut String, value: &str, attribute: bool) {
    for character in value.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\t' if attribute => out.push_str("&#9;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\r' if attribute => out.push_str("&#13;"),
            _ => out.push(character),
        }
    }
}

#[cfg(test)]
mod invariant_tests {
    #[test]
    fn retained_xml_attribute_budget_has_an_exact_byte_boundary() {
        let scan = super::StartTags::new("é");
        assert_eq!(scan.budget.get(), 1_000_020);
        assert!(scan.charge(1_000_020).is_ok());
        assert_eq!(scan.budget.get(), 0);
        assert_eq!(scan.charge(1), Err("Entity too big".to_owned()));
        assert_eq!(scan.budget.get(), 0);
        assert!(scan.charge(0).is_ok());
    }

    #[test]
    fn retained_xml_attribute_and_default_expansion_limits_are_observable() {
        for defaulted in [false, true] {
            for references in [20, 21] {
                let value = "a".repeat(100_000);
                let entity = format!("<!ENTITY e '{value}'>");
                let references_text = "&e;".repeat(references);
                let (declarations, body) = if defaulted {
                    (
                        format!("{entity}<!ATTLIST r a CDATA '{references_text}'>"),
                        "<r/>".to_owned(),
                    )
                } else {
                    (entity, format!("<r a='{references_text}'/>"))
                };
                let source = format!("<!DOCTYPE r [{declarations}]>{body}");
                let parsed = super::parse(&source);
                assert_eq!(parsed.well_formed, references == 20);
                let element = parsed
                    .tree
                    .children(parsed.tree.root())
                    .into_iter()
                    .find(|&node| parsed.tree.local_name(node) == Some("r"));
                if references == 20 {
                    assert_eq!(
                        parsed
                            .tree
                            .get_attribute(element.unwrap(), "a")
                            .unwrap()
                            .len(),
                        2_000_000
                    );
                } else {
                    assert!(element.is_none());
                    assert!(parsed
                        .tree
                        .text_content(parsed.tree.root())
                        .contains("Entity too big"));
                }
            }
        }
    }

    #[test]
    fn doctype_declaration_dispatch_preserves_next_markup() {
        for (source, tail) in [
            ("<!-- x -->rest", "rest"),
            ("<?p x?>rest", "rest"),
            ("<!ENTITY e 'value'>rest", "rest"),
            ("<!ATTLIST r a CDATA 'v'>rest", "rest"),
            ("%parameter;rest", "rest"),
            ("<!OTHER x='>'>rest", "rest"),
        ] {
            let mut tags = StartTags::new(source);
            tags.doctype_declaration(source);
            assert_eq!(tags.rest, tail, "{source}");
        }
    }

    use super::*;

    #[test]
    fn builder_rejects_a_missing_document_stack_without_attaching_nodes() {
        let source = "<r/>";
        let mut tree = Tree::empty_xml_document();
        let root = tree.root();
        let reader = reader_config().create_reader(source.as_bytes());
        let mut builder = Builder {
            tree: &mut tree,
            tags: StartTags::new(source),
            // Deliberately violate parent()'s documented document-stack invariant.
            open: Vec::new(),
            pending: None,
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            builder
                .event(
                    XmlEvent::StartElement {
                        name: OwnedName::local("r"),
                        attributes: Vec::new(),
                        namespace: XmlNamespace::empty(),
                    },
                    &reader,
                )
                .unwrap();
        }));
        assert!(result.is_err());
        assert!(tree.children(root).is_empty());
    }

    #[test]
    fn builder_preserves_attribute_failure_message_and_tag_position() {
        let source = "<!DOCTYPE r [<!ATTLIST r p:x CDATA 'v'>]><r/>";
        let mut tree = Tree::empty_xml_document();
        let root = tree.root();
        let mut reader = reader_config().create_reader(source.as_bytes());
        let mut builder = Builder {
            tree: &mut tree,
            tags: StartTags::new(source),
            open: vec![root],
            pending: None,
        };
        loop {
            let event = reader.next().unwrap();
            assert!(!matches!(event, XmlEvent::EndDocument));
            if let Err(error) = builder.event(event, &reader) {
                assert_eq!(
                    error.position(),
                    xml::common::TextPosition { row: 0, column: 43 }
                );
                assert_eq!(error.to_string(), "1:44 Attribute p:x prefix is unbound");
                break;
            }
        }
        assert_eq!(tree.children(root).len(), 1);
        assert_eq!(tree.node_type_id(tree.children(root)[0]), 10);
    }

    #[test]
    fn builder_accepts_document_boundaries_without_adding_nodes() {
        let source = "<r/>";
        let mut tree = Tree::empty_xml_document();
        let root = tree.root();
        let mut reader = reader_config().create_reader(source.as_bytes());
        let mut builder = Builder {
            tree: &mut tree,
            tags: StartTags::new(source),
            open: vec![root],
            pending: None,
        };
        loop {
            let event = reader.next().unwrap();
            let boundary = matches!(
                event,
                XmlEvent::StartDocument { .. } | XmlEvent::EndDocument
            );
            let ended = matches!(event, XmlEvent::EndDocument);
            let before = builder.tree.children(root);
            builder.flush();
            builder.event(event, &reader).unwrap();
            if boundary {
                assert_eq!(builder.tree.children(root), before);
                assert_eq!(builder.open, vec![root]);
                assert!(builder.pending.is_none());
            }
            if ended {
                break;
            }
        }
        let children = tree.children(root);
        assert_eq!(children.len(), 1);
        assert_eq!(tree.qualified_name(children[0]), Some("r"));
        assert!(tree.children(children[0]).is_empty());
    }
}
