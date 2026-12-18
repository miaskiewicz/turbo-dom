//! XML documents (turbo-dom#186): the XML parser behind an embedder's `DOMParser` XML
//! types (`parse_xml_document_units`) and the `XMLSerializer` interface.
//!
//! The XML is read by the xml-rs (`xml`) crate; its well-formedness error messages and
//! positions match Chrome 156's control (`xml_documents_chrome156.json`). Chrome's
//! document shape is reproduced on top: a character run becomes its Text node when the run starts and receives its data
//! when the next event arrives (an error in between leaves the node empty); an element's
//! namespace declarations come first, ordered by prefix; a well-formedness error inserts
//! Chrome's `<parsererror>` as the root element's first child, or as
//! `<html><body><parsererror>` when there is no root element yet.
use super::*;
use turbo_dom_parser::rtdom::tree::NodeType;

const XHTML_NAMESPACE: &str = "http://www.w3.org/1999/xhtml";
const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns/";
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

fn units(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

/// [`parse_xml_document_units`]' result: the `XMLDocument` and whether its source was
/// well-formed. A malformed source still yields a document (Chrome's `<parsererror>`
/// one); `well_formed` tells it apart from a valid document that holds a `parsererror`
/// element itself, without looking at the tree (turbo-surf's `responseXML`).
#[derive(Clone, Copy)]
pub struct ParsedXmlDocument<'s> {
    pub document: v8::Local<'s, v8::Object>,
    pub well_formed: bool,
}

pub(crate) use turbo_dom_parser::rtdom::xml_documents::{parse, parse_fragment};

fn record_key<'s>(scope: &mut v8::PinScope<'s, '_>, name: &str) -> v8::Local<'s, v8::String> {
    // invariant: engine-built name, far below V8's string length limit
    v8::String::new(scope, name).unwrap()
}

fn document_record<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    doc: v8::Local<'s, v8::Object>,
) -> v8::Local<'s, v8::Object> {
    if let Some(record) = collection_records::get(scope, doc)
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
    {
        return record;
    }
    let record = v8::Object::new(scope);
    let null = v8::null(scope);
    record.set_prototype(scope, null.into());
    collection_records::set(scope, doc, record.into());
    record
}

fn prototype_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Private> {
    let name = record_key(scope, "turbo.native.xml-document.prototype");
    v8::Private::for_api(scope, Some(name))
}

/// Parse `units` as an XML document of `content_type` (`application/xml`, `text/xml`,
/// `image/svg+xml` or `application/xhtml+xml`) into an inert `XMLDocument`, as Chrome
/// 156's `DOMParser.parseFromString` does: a well-formedness error yields Chrome's
/// `<parsererror>` document instead of throwing, and `well_formed` is false. Like [`parse_html_document_units`] the
/// embedder's inert-document initializer is not called; the embedder registers the
/// document itself.
pub fn parse_xml_document_units<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    units: &[u16],
    content_type: &str,
) -> ParsedXmlDocument<'s> {
    let parsed = parse(&String::from_utf16_lossy(units));
    let well_formed = parsed.well_formed;
    let doc = parse_html_tree_with(scope, parsed.tree, false, None);
    let record = document_record(scope, doc);
    let content = record_key(scope, "nativeContentType");
    let content_value = record_key(scope, content_type);
    record.create_data_property(scope, content.into(), content_value.into());
    if let Some(declaration) = parsed.declaration {
        let key = record_key(scope, "nativeXmlDeclaration");
        let value = record_key(scope, &declaration);
        record.create_data_property(scope, key.into(), value.into());
    }
    let global = scope.get_current_context().global(scope);
    let key = prototype_key(scope);
    if let Some(prototype) = global.get_private(scope, key) {
        doc.set_prototype(scope, prototype);
        dom_implementation::seed_clone_prototype(scope, doc, prototype);
    }
    ParsedXmlDocument {
        document: doc,
        well_formed,
    }
}

pub(super) fn seed_window<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    doc: v8::Local<'s, v8::Object>,
    content_type: &str,
    encoding: &str,
    declaration: Option<&str>,
) -> Option<()> {
    let record = document_record(scope, doc);
    for (name, value) in [
        ("nativeContentType", Some(content_type)),
        ("nativeEncoding", Some(encoding)),
        ("nativeXmlDeclaration", declaration),
    ] {
        if let Some(value) = value {
            let name = record_key(scope, name);
            let value = record_key(scope, value);
            if record.create_data_property(scope, name.into(), value.into()) != Some(true) {
                return None;
            }
        }
    }
    let global = scope.get_current_context().global(scope);
    let key = prototype_key(scope);
    let prototype = global.get_private(scope, key)?;
    if !prototype.is_object() || doc.set_prototype(scope, prototype) != Some(true) {
        return None;
    }
    Some(())
}

/// The XML declaration a parsed document keeps for `XMLSerializer`.
fn stored_declaration<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    doc: v8::Local<'s, v8::Object>,
) -> Option<String> {
    let record = collection_records::get(scope, doc)?.to_object(scope)?;
    let key = record_key(scope, "nativeXmlDeclaration");
    if record.has_own_property(scope, key.into()) != Some(true) {
        return None;
    }
    Some(record.get(scope, key.into())?.to_rust_string_lossy(scope))
}

// ---- XMLSerializer ------------------------------------------------------------------------

/// The in-scope prefix bindings (`""` is the default namespace).
#[derive(Clone)]
struct Scope(Vec<(String, String)>);

impl Scope {
    fn lookup(&self, prefix: &str) -> Option<&str> {
        self.0
            .iter()
            .rev()
            .find(|(bound, _)| bound == prefix)
            .map(|(_, namespace)| namespace.as_str())
    }
    fn bind(&mut self, prefix: &str, namespace: &str) {
        self.0.push((prefix.to_owned(), namespace.to_owned()));
    }
    /// A non-default prefix currently bound to `namespace`.
    fn prefix_for(&self, namespace: &str) -> Option<String> {
        self.0
            .iter()
            .rev()
            .find(|(prefix, bound)| {
                !prefix.is_empty() && bound == namespace && self.lookup(prefix) == Some(namespace)
            })
            .map(|(prefix, _)| prefix.clone())
    }
}

enum Task {
    Node(Handle, Scope),
    Close(String),
}

struct Serializer<'t> {
    tree: &'t Tree,
    out: String,
    generated: usize,
    pending: Vec<Task>,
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

impl Serializer<'_> {
    fn declare(&mut self, scope: &mut Scope, prefix: &str, namespace: &str) {
        if prefix.is_empty() {
            self.out.push_str(" xmlns=\"");
        } else {
            self.out.push_str(" xmlns:");
            self.out.push_str(prefix);
            self.out.push_str("=\"");
        }
        escape(&mut self.out, namespace, true);
        self.out.push('"');
        scope.bind(prefix, namespace);
    }
    fn children(&mut self, node: Handle, scope: &Scope) {
        for child in self.tree.children(node).into_iter().rev() {
            self.pending.push(Task::Node(child, scope.clone()));
        }
    }
    /// An attribute's serialized name, declaring (or generating) its prefix when needed.
    fn attribute_name(&mut self, scope: &mut Scope, attribute: &AttributeDataUtf16) -> String {
        let local = String::from_utf16_lossy(&attribute.local_name);
        let Some(namespace) = attribute.namespace.as_deref().map(String::from_utf16_lossy) else {
            return local;
        };
        if namespace == XMLNS_NAMESPACE {
            return String::from_utf16_lossy(&attribute.qualified_name);
        }
        if namespace == XML_NAMESPACE {
            return format!("xml:{local}");
        }
        let prefix = attribute
            .prefix
            .as_deref()
            .map(String::from_utf16_lossy)
            .filter(|prefix| scope.lookup(prefix).is_none_or(|bound| bound == namespace))
            .or_else(|| scope.prefix_for(&namespace))
            .unwrap_or_else(|| {
                self.generated += 1;
                format!("ns{}", self.generated)
            });
        if scope.lookup(&prefix) != Some(namespace.as_str()) {
            self.declare(scope, &prefix, &namespace);
        }
        format!("{prefix}:{local}")
    }
    fn element(&mut self, node: Handle, mut scope: Scope) {
        let tree = self.tree;
        let namespace = tree.namespace_uri(node).unwrap_or_default();
        let prefix = tree.prefix(node).unwrap_or_default();
        // invariant: every element has a qualified name
        let name = tree.qualified_name(node).unwrap().to_owned();
        let attributes = tree.attributes_units(node);
        // The element's own declarations are in scope for its name and attributes.
        for attribute in &attributes {
            if attribute.namespace.as_deref() == Some(units(XMLNS_NAMESPACE).as_slice()) {
                let declared = if attribute.prefix.is_some() {
                    String::from_utf16_lossy(&attribute.local_name)
                } else {
                    String::new()
                };
                scope.bind(&declared, &String::from_utf16_lossy(&attribute.value));
            }
        }
        self.out.push('<');
        self.out.push_str(&name);
        if scope.lookup(prefix) != Some(namespace) {
            self.declare(&mut scope, prefix, namespace);
        }
        for attribute in &attributes {
            let attribute_name = self.attribute_name(&mut scope, attribute);
            self.out.push(' ');
            self.out.push_str(&attribute_name);
            self.out.push_str("=\"");
            escape(
                &mut self.out,
                &String::from_utf16_lossy(&attribute.value),
                true,
            );
            self.out.push('"');
        }
        let empty = tree.children(node).is_empty();
        let html = namespace == XHTML_NAMESPACE;
        if empty && !html {
            self.out.push_str("/>");
        } else if empty && turbo_dom_parser::rtdom::serialize::is_void(&name) {
            self.out.push_str(" />");
        } else {
            self.out.push('>');
            self.pending.push(Task::Close(name));
            self.children(node, &scope);
        }
    }
    fn doctype(&mut self, node: Handle) {
        let tree = self.tree;
        let public = tree.doctype_public_id(node).unwrap_or_default();
        let system = tree.doctype_system_id(node).unwrap_or_default();
        self.out.push_str("<!DOCTYPE ");
        self.out
            .push_str(tree.doctype_name(node).unwrap_or_default());
        if !public.is_empty() {
            self.out.push_str(" PUBLIC \"");
            self.out.push_str(public);
            self.out.push('"');
        } else if !system.is_empty() {
            self.out.push_str(" SYSTEM");
        }
        if !system.is_empty() {
            self.out.push_str(" \"");
            self.out.push_str(system);
            self.out.push('"');
        }
        self.out.push('>');
    }
    fn node(&mut self, node: Handle, scope: Scope) {
        let tree = self.tree;
        let data = tree.node_value(node).unwrap_or_default();
        match tree.node_type(node) {
            NodeType::Element => self.element(node, scope),
            NodeType::Document | NodeType::Fragment => self.children(node, &scope),
            NodeType::Text => escape(&mut self.out, &data, false),
            NodeType::CDataSection => {
                self.out.push_str("<![CDATA[");
                self.out.push_str(&data);
                self.out.push_str("]]>");
            }
            NodeType::Comment => {
                self.out.push_str("<!--");
                self.out.push_str(&data);
                self.out.push_str("-->");
            }
            NodeType::ProcessingInstruction => {
                self.out.push_str("<?");
                self.out
                    .push_str(tree.processing_instruction_target(node).unwrap_or_default());
                self.out.push(' ');
                self.out.push_str(&data);
                self.out.push_str("?>");
            }
            NodeType::Doctype => self.doctype(node),
            // Chrome serializes an Attr node as nothing.
            NodeType::Attribute => {}
        }
    }
}

/// Chrome's XML serialization of `node` (`XMLSerializer.serializeToString`), with a
/// parsed document's XML declaration first.
pub(crate) fn serialize(tree: &Tree, node: Handle, declaration: Option<&str>) -> String {
    let root = Scope(vec![
        ("xml".to_owned(), XML_NAMESPACE.to_owned()),
        (String::new(), String::new()),
    ]);
    let mut serializer = Serializer {
        tree,
        out: declaration.unwrap_or_default().to_owned(),
        generated: 0,
        pending: vec![Task::Node(node, root)],
    };
    while let Some(task) = serializer.pending.pop() {
        match task {
            Task::Node(node, scope) => serializer.node(node, scope),
            Task::Close(name) => {
                serializer.out.push_str("</");
                serializer.out.push_str(&name);
                serializer.out.push('>');
            }
        }
    }
    serializer.out
}

fn invoke<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
) -> Option<v8::Local<'s, v8::Value>> {
    let operation = args.get(0).to_rust_string_lossy(scope);
    let target = v8::Local::<v8::Object>::try_from(args.get(1)).ok()?;
    if operation == "prototype" {
        let global = scope.get_current_context().global(scope);
        let key = prototype_key(scope);
        global.set_private(scope, key, target.into());
        return Some(v8::undefined(scope).into());
    }
    let _dom = DomScope::for_object(scope, target);
    let handle = handle_of(scope, target)?;
    let declaration = if with_tree(|tree| tree.node_type_id(handle)) == Some(9) {
        stored_declaration(scope, target)
    } else {
        None
    };
    let text = with_tree(|tree| serialize(tree, handle, declaration.as_deref()))?;
    Some(unit_string(scope, &units(&text)).into())
}

fn dispatch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    if let Some(value) = invoke(scope, &args) {
        rv.set(value);
    }
}

pub(crate) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__xmlDocumentsNative", dispatch);
    run_js(scope, include_str!("xml_documents.js"));
}

// ---- innerHTML / outerHTML in XML documents -------------------------------------------------

fn current_document_is_xml(scope: &mut v8::PinScope) -> bool {
    let Some(root) = with_tree(Tree::root) else {
        return false;
    };
    let doc = wrap(scope, root);
    dom_implementation::is_xml_document(scope, doc)
}

/// The innerHTML / outerHTML getters of a node of an XML document: the XML serialization
/// (each child of innerHTML starts with no prefixes in scope, like Chrome). None for
/// HTML documents.
pub(crate) fn markup(scope: &mut v8::PinScope, node: Handle, outer: bool) -> Option<Vec<u16>> {
    if !current_document_is_xml(scope) {
        return None;
    }
    let text = with_tree(|tree| {
        if outer {
            serialize(tree, node, None)
        } else {
            tree.children(node)
                .into_iter()
                .map(|child| serialize(tree, child, None))
                .collect::<String>()
        }
    })?;
    Some(units(&text))
}

/// The innerHTML / outerHTML setters of an XML document: the markup parses as an XML
/// fragment in the context element's namespace scope; ill-formed markup throws Chrome's
/// SyntaxError. False (nothing done) for HTML documents.
pub(crate) fn set_markup(
    scope: &mut v8::PinScope,
    node: Handle,
    context: Handle,
    html: &[u16],
    outer: bool,
) -> bool {
    if !current_document_is_xml(scope) {
        return false;
    }
    let markup = String::from_utf16_lossy(html);
    let Some(nodes) = with_tree_mut(|tree| parse_fragment(tree, context, &markup)).flatten() else {
        let property = if outer { "outerHTML" } else { "innerHTML" };
        throw_dom_error(
            scope,
            "SyntaxError",
            &format!("Failed to set the '{property}' property on 'Element': The provided markup is invalid XML, and therefore cannot be inserted into an XML document."),
        );
        return true;
    };
    if outer {
        dom_mutations::insert(scope, context, &nodes, Some(node), &[node]);
    } else {
        dom_mutations::replace_children_snapshot(scope, node, &nodes);
    }
    true
}
