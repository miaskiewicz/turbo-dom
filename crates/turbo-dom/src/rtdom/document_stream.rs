//! Incremental UTF-16 HTML input over an existing native document.
use super::{core, parser_units, unit_tokenizer, Handle, NodeType, Tree};
use html5ever::tree_builder::{
    ElementFlags, NodeOrText, QuirksMode, TreeBuilder, TreeBuilderOpts, TreeSink,
};
use html5ever::{tendril::StrTendril, Attribute, QualName, TokenizerResult};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};
use unit_tokenizer::{BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts};

/// A streaming sanitizer's decision for a newly inserted parser node.
pub enum FragmentAction {
    Keep,
    Drop,
    Unwrap,
}
/// A private host filter; it runs without guest callbacks while the parser owns the tree.
pub type FragmentFilter = Rc<dyn Fn(&mut Tree, Handle) -> FragmentAction>;
/// Parser effects a host must replay when live wrappers migrate to another tree.
pub enum FragmentMutation {
    Insert {
        parent: Handle,
        before: Option<Handle>,
        node: Handle,
    },
    Text {
        parent: Handle,
        before: Option<Handle>,
        node: Handle,
        units: Vec<u16>,
    },
    Remove {
        node: Handle,
    },
    Template {
        template: Handle,
        content: Handle,
    },
}

/// A declarative root attached by a document stream; the host registers its IDL state.
pub struct StreamShadowRoot {
    pub root: Handle,
    pub mode: String,
    pub clonable: bool,
    pub serializable: bool,
    pub delegates_focus: bool,
    pub manual: bool,
    pub target: Option<Vec<u16>>,
}

struct Node {
    handle: Handle,
    name: Option<QualName>,
}
type TemplateRoots = std::collections::HashMap<Handle, (Weak<Node>, Rc<Node>)>;
struct Sink {
    tree: RefCell<Option<Tree>>,
    document: Rc<Node>,
    nodes: RefCell<Vec<Weak<Node>>>,
    output: RefCell<std::collections::HashMap<Handle, (Handle, Option<Handle>)>>,
    filter: Option<FragmentFilter>,
    inserted: RefCell<Vec<Handle>>,
    custom_created: Cell<bool>,
    created: RefCell<Vec<Handle>>,
    mutations: RefCell<Vec<FragmentMutation>>,
    templates: RefCell<TemplateRoots>,
    discarded: RefCell<std::collections::HashSet<Handle>>,
    declarative: bool,
    shadow_error: Cell<bool>,
    shadow_roots: RefCell<Vec<StreamShadowRoot>>,
}
impl Sink {
    fn note_custom_element(&self, name: &QualName, attrs: &[Attribute]) {
        self.custom_created.set(
            self.custom_created.get()
                || (name.ns.as_ref() == "http://www.w3.org/1999/xhtml"
                    && (name.local.contains('-')
                        || attrs.iter().any(|a| a.name.local.as_ref() == "is"))),
        );
    }
    fn tree<R>(&self, f: impl FnOnce(&mut Tree) -> R) -> R {
        f(self
            .tree
            .borrow_mut()
            .as_mut()
            .expect("parser owns its tree during feed"))
    }
    fn node(&self, handle: Handle, name: Option<QualName>) -> Rc<Node> {
        let node = Rc::new(Node { handle, name });
        self.nodes.borrow_mut().push(Rc::downgrade(&node));
        if !self.output.borrow().is_empty() {
            self.created.borrow_mut().push(handle);
        }
        node
    }
    fn remove(&self, node: Handle) {
        self.tree(|tree| {
            let Some(parent) = tree.parent(node) else {
                return;
            };
            tree.remove_child(parent, node);
            if !self.output.borrow().is_empty() {
                self.mutations
                    .borrow_mut()
                    .push(FragmentMutation::Remove { node });
            }
        });
    }
    fn insert_handle(&self, parent: Handle, before: Option<Handle>, node: Handle, record: bool) {
        let (parent, before) = self.destination(parent, before);
        self.remove(node);
        self.tree(|tree| {
            let discarded = self.discarded.borrow().contains(&parent);
            if let Some(filter) = &self.filter {
                match filter(tree, node) {
                    FragmentAction::Drop => {
                        self.discarded.borrow_mut().insert(node);
                        return;
                    }
                    FragmentAction::Unwrap => {
                        self.output.borrow_mut().insert(node, (parent, before));
                        return;
                    }
                    FragmentAction::Keep => {}
                }
            }
            tree.insert_before(parent, node, before);
            if discarded {
                self.discarded.borrow_mut().insert(node);
                return;
            }
            if !self.output.borrow().is_empty() {
                self.inserted.borrow_mut().push(node);
                if record {
                    self.mutations.borrow_mut().push(FragmentMutation::Insert {
                        parent,
                        before,
                        node,
                    });
                }
            }
        });
    }
    fn destination(&self, parent: Handle, before: Option<Handle>) -> (Handle, Option<Handle>) {
        self.output
            .borrow()
            .get(&parent)
            .copied()
            .unwrap_or((parent, before))
    }
    fn insert(&self, parent: Handle, before: Option<Handle>, child: NodeOrText<Rc<Node>>) {
        match child {
            NodeOrText::AppendNode(node) => self.insert_handle(parent, before, node.handle, true),
            NodeOrText::AppendText(text) => {
                let (parent, before) = self.destination(parent, before);
                let units = parser_units::decode(&text);
                let (node, created) = self.tree(|tree| {
                    let previous = before.map_or_else(
                        || tree.last_child(parent),
                        |node| tree.previous_sibling(node),
                    );
                    if let Some(previous) =
                        previous.filter(|&node| tree.node_type(node) == NodeType::Text)
                    {
                        let mut joined = tree.node_value_utf16(previous).unwrap_or_default();
                        joined.extend_from_slice(&units);
                        tree.set_text_content_utf16(previous, &joined);
                        (previous, false)
                    } else {
                        (tree.create_text_node_utf16(&units), true)
                    }
                });
                if created {
                    self.insert_handle(parent, before, node, false);
                    if !self.output.borrow().is_empty() {
                        self.created.borrow_mut().push(node);
                    }
                }
                if !self.output.borrow().is_empty() && !self.discarded.borrow().contains(&parent) {
                    self.mutations.borrow_mut().push(FragmentMutation::Text {
                        parent,
                        before,
                        node,
                        units,
                    });
                }
            }
        }
    }
}
fn qualified(name: &QualName) -> Vec<u16> {
    let mut result = name.prefix.as_ref().map_or_else(Vec::new, |prefix| {
        let mut units = parser_units::decode(prefix);
        units.push(58);
        units
    });
    result.extend(parser_units::decode(&name.local));
    result
}
fn attributes(tree: &mut Tree, owner: Handle, attrs: Vec<Attribute>, missing_only: bool) {
    for attr in attrs {
        let namespace = parser_units::decode(&attr.name.ns);
        let namespace = if tree.null_fragment_script(tree.local_name(owner).unwrap_or_default()) {
            super::parsed_xml_script_attribute_namespace(
                attr.name
                    .prefix
                    .as_ref()
                    .map_or("", |prefix| prefix.as_ref()),
                attr.name.local.as_ref(),
            )
            .map_or(namespace, |namespace| {
                namespace.encode_utf16().collect::<Vec<_>>()
            })
        } else {
            namespace
        };
        let namespace = (!namespace.is_empty()).then_some(namespace.as_slice());
        let local = parser_units::decode(&attr.name.local);
        if !missing_only
            || tree
                .get_attribute_ns_units(owner, namespace, &local)
                .is_none()
        {
            tree.set_attribute_ns_units(
                owner,
                namespace,
                &qualified(&attr.name),
                &parser_units::decode(&attr.value),
            );
        }
    }
}
impl TreeSink for Sink {
    type Handle = Rc<Node>;
    type Output = Self;
    type ElemName<'a> = html5ever::ExpandedName<'a>;
    fn finish(self) -> Self {
        unreachable!("DocumentStream drives the tokenizer directly, never TendrilSink::finish")
    }
    fn parse_error(&self, _msg: Cow<'static, str>) {}
    fn get_document(&self) -> Rc<Node> {
        self.document.clone()
    }
    fn elem_name<'a>(&'a self, target: &'a Rc<Node>) -> html5ever::ExpandedName<'a> {
        target.name.as_ref().expect("element handle").expanded()
    }
    fn create_element(
        &self,
        name: QualName,
        attrs: Vec<Attribute>,
        _flags: ElementFlags,
    ) -> Rc<Node> {
        self.note_custom_element(&name, &attrs);
        // Builder rejects template start tags before the tree builder sees them.
        let handle = self.tree(|tree| {
            let namespace = parser_units::decode(&name.ns);
            let namespace = if tree.null_fragment_script(name.local.as_ref()) {
                None
            } else {
                Some(namespace.as_slice())
            };
            let handle = tree.create_element_namespace_units(namespace, &qualified(&name));
            attributes(tree, handle, attrs, false);
            handle
        });
        self.node(handle, Some(name))
    }
    fn create_comment(&self, text: StrTendril) -> Rc<Node> {
        if let Some(instruction) = text.strip_prefix(unit_tokenizer::PROCESSING_INSTRUCTION) {
            let (target, data) = instruction
                .split_once(' ')
                .expect("tokenizer terminates the instruction target");
            return self.create_pi(target.into(), data.into());
        }
        let handle = self.tree(|tree| tree.create_comment_utf16(&parser_units::decode(&text)));
        self.node(handle, None)
    }
    fn create_pi(&self, target: StrTendril, data: StrTendril) -> Rc<Node> {
        let handle = self.tree(|tree| {
            tree.create_processing_instruction_units(
                &parser_units::decode(&target),
                &parser_units::decode(&data),
            )
        });
        self.node(handle, None)
    }
    fn append(&self, parent: &Rc<Node>, child: NodeOrText<Rc<Node>>) {
        self.insert(parent.handle, None, child);
    }
    fn append_based_on_parent_node(
        &self,
        element: &Rc<Node>,
        previous: &Rc<Node>,
        child: NodeOrText<Rc<Node>>,
    ) {
        let parent = self.tree(|tree| tree.parent(element.handle));
        match parent {
            Some(parent) => self.insert(parent, Some(element.handle), child),
            None => self.append(previous, child),
        }
    }
    fn append_doctype_to_document(&self, name: StrTendril, public: StrTendril, system: StrTendril) {
        let node = self.tree(|tree| {
            tree.create_document_type_units(
                &parser_units::decode(&name),
                &parser_units::decode(&public),
                &parser_units::decode(&system),
            )
        });
        self.insert_handle(self.document.handle, None, node, true);
    }
    fn allow_declarative_shadow_roots(&self, _parent: &Rc<Node>) -> bool {
        self.declarative
    }
    fn attach_declarative_shadow(
        &self,
        host: &Rc<Node>,
        template: &Rc<Node>,
        _attrs: &[Attribute],
    ) -> bool {
        let info = self.tree(|tree| {
            let tag = tree.local_name(host.handle).unwrap_or("");
            let valid = tree.node_type_id(host.handle) == 1
                && tree.namespace_id(host.handle) == 0
                && (tag.contains('-')
                    || matches!(
                        tag,
                        "article"
                            | "aside"
                            | "blockquote"
                            | "body"
                            | "div"
                            | "footer"
                            | "h1"
                            | "h2"
                            | "h3"
                            | "h4"
                            | "h5"
                            | "h6"
                            | "header"
                            | "main"
                            | "nav"
                            | "p"
                            | "section"
                            | "span"
                    ));
            if !valid || tree.shadow_root(host.handle).is_some() {
                return None;
            }
            let mode = tree
                .get_attribute(template.handle, "shadowrootmode")?
                .to_ascii_lowercase();
            if !matches!(mode.as_str(), "open" | "closed") {
                return None;
            }
            let clonable = tree
                .get_attribute(template.handle, "shadowrootclonable")
                .is_some();
            let serializable = tree
                .get_attribute(template.handle, "shadowrootserializable")
                .is_some();
            let delegates_focus = tree
                .get_attribute(template.handle, "shadowrootdelegatesfocus")
                .is_some();
            let manual = tree
                .get_attribute(template.handle, "shadowrootslotassignment")
                .is_some_and(|value| value.eq_ignore_ascii_case("manual"));
            let target =
                tree.get_attribute_ns_utf16(template.handle, None, "shadowrootreferencetarget");
            let root = tree.attach_shadow(host.handle);
            Some(StreamShadowRoot {
                root,
                mode,
                clonable,
                serializable,
                delegates_focus,
                manual,
                target,
            })
        });
        let Some(info) = info else {
            self.shadow_error.set(true);
            return false;
        };
        let content = self.node(info.root, None);
        self.templates
            .borrow_mut()
            .insert(template.handle, (Rc::downgrade(template), content));
        self.shadow_roots.borrow_mut().push(info);
        true
    }
    fn get_template_contents(&self, target: &Rc<Node>) -> Rc<Node> {
        if let Some((_, content)) = self.templates.borrow().get(&target.handle) {
            return content.clone();
        }
        let fragment = self.tree(|tree| {
            let fragment = tree.create_document_fragment();
            // This is the parser's template representation, not a DOM append
            // (which would splice the fragment's children into the template).
            tree.ensure_children(target.handle).push(fragment);
            tree.parent_ov.insert(fragment, Some(target.handle));
            fragment
        });
        let content = self.node(fragment, None);
        self.templates
            .borrow_mut()
            .insert(target.handle, (Rc::downgrade(target), content.clone()));
        if !self.discarded.borrow().contains(&target.handle) {
            self.mutations
                .borrow_mut()
                .push(FragmentMutation::Template {
                    template: target.handle,
                    content: fragment,
                });
        }
        content
    }
    fn same_node(&self, a: &Rc<Node>, b: &Rc<Node>) -> bool {
        a.handle == b.handle
    }
    fn set_quirks_mode(&self, mode: QuirksMode) {
        self.tree(|tree| {
            let value = if mode == QuirksMode::Quirks {
                "BackCompat"
            } else {
                "CSS1Compat"
            };
            if tree.compat_mode != value {
                tree.compat_mode = value;
                tree.bump_unscoped();
            }
        });
    }
    fn append_before_sibling(&self, _sibling: &Rc<Node>, _child: NodeOrText<Rc<Node>>) {
        // html5ever 0.39 never constructs its BeforeSibling insertion variant.
        unreachable!("tree builder never requests BeforeSibling; foster insertion uses append_based_on_parent_node")
    }
    fn add_attrs_if_missing(&self, target: &Rc<Node>, attrs: Vec<Attribute>) {
        self.tree(|tree| attributes(tree, target.handle, attrs, true));
    }
    fn remove_from_parent(&self, target: &Rc<Node>) {
        self.remove(target.handle);
    }
    fn reparent_children(&self, node: &Rc<Node>, parent: &Rc<Node>) {
        for child in self.tree(|tree| tree.children(node.handle)) {
            self.insert_handle(parent.handle, None, child, true);
        }
    }
    fn is_mathml_annotation_xml_integration_point(&self, node: &Rc<Node>) -> bool {
        self.tree(|tree| {
            tree.get_attribute(node.handle, "encoding")
                .is_some_and(|value| {
                    value.eq_ignore_ascii_case("text/html")
                        || value.eq_ignore_ascii_case("application/xhtml+xml")
                })
        })
    }
}
struct Builder {
    inner: TreeBuilder<Rc<Node>, Sink>,
    scripting: bool,
    fragment: bool,
    yield_custom: Cell<bool>,
    paused: Cell<bool>,
    unsupported: RefCell<Option<&'static str>>,
}
impl Builder {
    fn unsupported_token(&self, token: &Token) -> Option<&'static str> {
        if self.fragment {
            return None;
        }
        let Token::TagToken(tag) = token else {
            return None;
        };
        if tag.kind != html5ever::tokenizer::StartTag {
            return None;
        }
        self.unsupported_start_tag(tag)
    }
    fn unsupported_start_tag(&self, tag: &html5ever::tokenizer::Tag) -> Option<&'static str> {
        if self.scripting && tag.name.as_ref() == "script" {
            Some("script elements in live document streams are not supported")
        } else if tag.name.as_ref() == "template"
            && !(self.inner.sink.declarative
                && tag.attrs.iter().any(|a| {
                    a.name.local.as_ref() == "shadowrootmode"
                        && matches!(a.value.as_ref(), "open" | "closed")
                }))
        {
            Some("template contents in document streams are not supported")
        } else if tag.name.contains('-') || tag.attrs.iter().any(|a| a.name.local.as_ref() == "is")
        {
            Some("document.write custom-element construction is not supported")
        } else {
            None
        }
    }
    fn normalize_declarative_token(&self, token: &mut Token) {
        if !self.fragment && self.inner.sink.declarative {
            if let Token::TagToken(tag) = token {
                if tag.kind == html5ever::tokenizer::StartTag && tag.name.as_ref() == "template" {
                    normalize_shadow_attributes(tag);
                }
            }
        }
    }
}
fn normalize_shadow_attributes(tag: &mut html5ever::tokenizer::Tag) {
    for attr in &mut tag.attrs {
        if attr.name.local.as_ref() == "shadowrootmode" {
            if attr.value.eq_ignore_ascii_case("open") {
                attr.value = "open".into();
            } else if attr.value.eq_ignore_ascii_case("closed") {
                attr.value = "closed".into();
            }
        }
    }
}
impl TokenSink for Builder {
    type Handle = Rc<Node>;
    fn process_token(&self, mut token: Token, line: u64) -> TokenSinkResult<Rc<Node>> {
        self.normalize_declarative_token(&mut token);
        if let Some(reason) = self.unsupported_token(&token) {
            *self.unsupported.borrow_mut() = Some(reason);
            return TokenSinkResult::Script(self.inner.sink.document.clone());
        }
        let declarative_template = !self.fragment
            && matches!(&token, Token::TagToken(tag)
            if tag.kind == html5ever::tokenizer::StartTag && tag.name.as_ref() == "template");
        let previous_roots = self.inner.sink.shadow_roots.borrow().len();
        self.inner.sink.custom_created.set(false);
        let result = self.inner.process_token(core::chrome_doctype(token), line);
        if self.inner.sink.shadow_error.replace(false)
            || (declarative_template
                && self.inner.sink.shadow_roots.borrow().len() == previous_roots)
        {
            *self.unsupported.borrow_mut() =
                Some("declarative shadow host in document stream is not supported");
            return TokenSinkResult::Script(self.inner.sink.document.clone());
        }
        if self.yield_custom.get() && self.inner.sink.custom_created.get() {
            self.paused.set(true);
            return TokenSinkResult::Script(self.inner.sink.document.clone());
        }
        result
    }
    fn end(&self) {
        self.inner.end();
    }
    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        self.inner
            .adjusted_current_node_present_but_not_in_html_namespace()
    }
}
/// An incremental parser associated with one native tree. The embedder must pin
/// [`Self::roots`] during collection and provide the same tree on every call.
/// No guest callback is invoked while the parser temporarily owns the tree.
pub struct DocumentStream {
    tokenizer: Tokenizer<Builder>,
    input: BufferQueue,
    closed: bool,
    incarnation: u64,
}
struct Loan<'a> {
    destination: &'a mut Tree,
    source: &'a RefCell<Option<Tree>>,
}
impl Drop for Loan<'_> {
    fn drop(&mut self) {
        *self.destination = self
            .source
            .borrow_mut()
            .take()
            .expect("borrowed parser tree");
    }
}
impl DocumentStream {
    /// Open a parser on an empty Document node. Existing contents are rejected
    /// without mutation; embedders must perform their document-open lifecycle first.
    ///
    /// # Errors
    /// Returns an error when the native root is not an empty document.
    pub fn new(tree: &mut Tree, scripting: bool) -> Result<Self, &'static str> {
        Self::new_with_declarative(tree, scripting, false)
    }
    pub fn new_with_declarative(
        tree: &mut Tree,
        scripting: bool,
        declarative: bool,
    ) -> Result<Self, &'static str> {
        if tree.node_type_id(tree.root()) != 9 || !tree.children(tree.root()).is_empty() {
            return Err("document stream requires an empty Document");
        }
        if tree.compat_mode != "CSS1Compat" {
            tree.compat_mode = "CSS1Compat";
            tree.bump_unscoped();
        }
        let incarnation = tree.document_incarnation();
        let document = Rc::new(Node {
            handle: tree.root(),
            name: None,
        });
        let sink = Sink {
            tree: RefCell::new(None),
            document,
            nodes: RefCell::new(Vec::new()),
            output: RefCell::new(std::collections::HashMap::default()),
            filter: None,
            inserted: RefCell::new(Vec::new()),
            custom_created: Cell::new(false),
            created: RefCell::new(Vec::new()),
            mutations: RefCell::new(Vec::new()),
            templates: RefCell::new(std::collections::HashMap::default()),
            discarded: RefCell::new(std::collections::HashSet::default()),
            declarative,
            shadow_error: Cell::new(false),
            shadow_roots: RefCell::new(Vec::new()),
        };
        let inner = TreeBuilder::new(
            sink,
            TreeBuilderOpts {
                scripting_enabled: scripting,
                ..Default::default()
            },
        );
        Ok(Self {
            tokenizer: Tokenizer::new(
                Builder {
                    inner,
                    scripting,
                    fragment: false,
                    yield_custom: Cell::new(false),
                    paused: Cell::new(false),
                    unsupported: RefCell::new(None),
                },
                TokenizerOpts {
                    processing_instructions: tree.processing_instructions(),
                    ..Default::default()
                },
            ),
            input: BufferQueue::default(),
            closed: false,
            incarnation,
        })
    }
    /// Open an incremental fragment parser in the given element's context.
    /// Top-level tokens insert into `target` before the fixed insertion anchor.
    /// Keep [`Self::roots`] pinned until the parser is closed or discarded.
    ///
    /// # Errors
    /// Returns an error if the context is not a live element.
    pub fn new_fragment(
        tree: &mut Tree,
        context: Handle,
        target: Handle,
        before: Option<Handle>,
        filter: Option<FragmentFilter>,
    ) -> Result<Self, &'static str> {
        if !tree.is_live(context) || tree.node_type_id(context) != 1 {
            return Err("fragment stream requires an Element context");
        }
        let (name, _) = tree.fragment_context(context, true);
        let incarnation = tree.document_incarnation();
        let document = Rc::new(Node {
            handle: tree.create_document_fragment(),
            name: None,
        });
        let context = Rc::new(Node {
            handle: context,
            name: Some(name),
        });
        let sink = Sink {
            tree: RefCell::new(Some(std::mem::replace(tree, Tree::parse("")))),
            document,
            nodes: RefCell::new(vec![Rc::downgrade(&context)]),
            output: RefCell::new(std::collections::HashMap::default()),
            filter: None,
            inserted: RefCell::new(Vec::new()),
            custom_created: Cell::new(false),
            created: RefCell::new(Vec::new()),
            mutations: RefCell::new(Vec::new()),
            templates: RefCell::new(std::collections::HashMap::default()),
            discarded: RefCell::new(std::collections::HashSet::default()),
            declarative: false,
            shadow_error: Cell::new(false),
            shadow_roots: RefCell::new(Vec::new()),
        };
        let mut inner =
            TreeBuilder::new_for_fragment(sink, context, None, TreeBuilderOpts::default());
        let initial_state = Some(inner.tokenizer_state_for_context_elem(false));
        *tree = inner.sink.tree.borrow_mut().take().unwrap();
        let root = tree.first_child(inner.sink.document.handle).unwrap();
        inner
            .sink
            .output
            .borrow_mut()
            .insert(root, (target, before));
        inner.sink.filter = filter;
        inner.sink.inserted.borrow_mut().clear();
        let parser = Self {
            tokenizer: Tokenizer::new(
                Builder {
                    inner,
                    scripting: false,
                    fragment: true,
                    yield_custom: Cell::new(false),
                    paused: Cell::new(false),
                    unsupported: RefCell::new(None),
                },
                TokenizerOpts {
                    initial_state,
                    processing_instructions: tree.processing_instructions(),
                    ..Default::default()
                },
            ),
            input: BufferQueue::default(),
            closed: false,
            incarnation,
        };
        Ok(parser)
    }
    /// Drain the nodes inserted by the last feed for host lifecycle hooks.
    pub fn take_inserted(&self) -> Vec<Handle> {
        std::mem::take(&mut *self.tokenizer.sink.inner.sink.inserted.borrow_mut())
    }
    pub fn take_shadow_roots(&self) -> Vec<StreamShadowRoot> {
        std::mem::take(&mut *self.tokenizer.sink.inner.sink.shadow_roots.borrow_mut())
    }
    /// Drain newly allocated parser nodes, including template fragments and text.
    pub fn take_created(&self) -> Vec<Handle> {
        std::mem::take(&mut *self.tokenizer.sink.inner.sink.created.borrow_mut())
    }
    /// Drain parser effects for wrappers moved to a different native document.
    pub fn take_mutations(&self) -> Vec<FragmentMutation> {
        std::mem::take(&mut *self.tokenizer.sink.inner.sink.mutations.borrow_mut())
    }
    /// Ask the host to construct custom elements before their child tokens.
    /// A yielded parser resumes by writing an empty slice (or closing again).
    pub fn yield_custom_elements(&self, enabled: bool) {
        self.tokenizer.sink.yield_custom.set(enabled);
    }
    /// Whether this feed yielded at a parser-created custom element.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.tokenizer.sink.paused.get()
    }
    /// Handles still referenced by parser stacks, including detached open elements.
    pub fn roots(&self) -> Vec<Handle> {
        self.tokenizer
            .sink
            .inner
            .sink
            .templates
            .borrow_mut()
            .retain(|_, (host, _)| host.strong_count() != 0);
        let mut nodes = self.tokenizer.sink.inner.sink.nodes.borrow_mut();
        nodes.retain(|node| node.strong_count() != 0);
        let mut roots: Vec<_> = nodes
            .iter()
            .filter_map(Weak::upgrade)
            .map(|node| node.handle)
            .collect();
        let live: std::collections::HashSet<_> = roots.iter().copied().collect();
        let sink = &self.tokenizer.sink.inner.sink;
        sink.output
            .borrow_mut()
            .retain(|node, _| live.contains(node));
        sink.discarded
            .borrow_mut()
            .retain(|node| live.contains(node));
        roots.push(sink.document.handle);
        for &(parent, before) in sink.output.borrow().values() {
            roots.push(parent);
            roots.extend(before);
        }
        roots
    }
    /// Feed another `DOMString` without reparsing or replacing earlier nodes.
    pub fn write(&mut self, tree: &mut Tree, units: &[u16]) -> Result<(), &'static str> {
        if tree.document_incarnation() != self.incarnation {
            return Err("document stream owner changed");
        }
        if self.closed {
            return Err("document stream is closed");
        }
        self.input.push_back(parser_units::encode(units).into());
        self.drive(tree, false)
    }
    /// Finish pending tokens and the parser's open-element stack.
    pub fn close(&mut self, tree: &mut Tree) -> Result<(), &'static str> {
        if tree.document_incarnation() != self.incarnation {
            return Err("document stream owner changed");
        }
        if self.closed {
            self.tokenizer.sink.paused.set(false);
            return Ok(());
        }
        self.drive(tree, true)
    }
    fn drive(&mut self, tree: &mut Tree, close: bool) -> Result<(), &'static str> {
        self.tokenizer.sink.paused.set(false);
        let sink = &self.tokenizer.sink.inner.sink;
        *sink.tree.borrow_mut() = Some(std::mem::replace(tree, Tree::parse("")));
        let _loan = Loan {
            destination: tree,
            source: &sink.tree,
        };
        while !matches!(self.tokenizer.feed(&self.input), TokenizerResult::Done) {
            if let Some(error) = *self.tokenizer.sink.unsupported.borrow() {
                self.closed = true;
                return Err(error);
            }
            if self.tokenizer.sink.paused.get() {
                return Ok(());
            }
        }
        if close {
            self.tokenizer.end();
            self.closed = true;
        }
        Ok(())
    }
}

/// The reason a `Tree::document_write` single-shot splice did not run.
///
/// The spec's `document.write(markup)` algorithm (HTML5 §13.2.6) first checks
/// the parser's insertion point: if the document is fully parsed and closed,
/// it runs `document.open()` to clear and restart. This Rust-side facade
/// refuses that destructive step and surfaces [`DocumentWriteError::AfterLoad`]
/// instead, so the embedder decides whether to clear the Document (mimicking
/// Chrome's warning + reopen) or to drop the write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentWriteError {
    /// The Document already has children: either a prior parse has finished,
    /// or the Document was populated by hand. Chrome's `document.write` would
    /// clear + reopen; this facade leaves that decision to the embedder.
    AfterLoad,
    /// The underlying [`DocumentStream`] rejected the write (e.g. a rejected
    /// `<script>` with scripting on, a declarative shadow violation, a
    /// mismatched document incarnation).
    Stream(&'static str),
}

impl std::fmt::Display for DocumentWriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AfterLoad => f.write_str(
                "document.write after the document is fully loaded is refused; clear the \
                 Document (open()) first if a destructive reopen is intended",
            ),
            Self::Stream(message) => write!(f, "document stream rejected the write: {message}"),
        }
    }
}

impl std::error::Error for DocumentWriteError {}

/// Drive a fresh `DocumentStream` over `units` (optionally with a trailing
/// newline for `writeln`) and close it. Shared by `Tree::document_write` /
/// `Tree::document_writeln` to keep both at cyclomatic complexity 3.
fn splice(tree: &mut Tree, mut units: Vec<u16>, newline: bool) -> Result<(), DocumentWriteError> {
    if !tree.children(tree.root()).is_empty() {
        return Err(DocumentWriteError::AfterLoad);
    }
    let mut parser = DocumentStream::new(tree, false).map_err(DocumentWriteError::Stream)?;
    if newline {
        units.push(u16::from(b'\n'));
    }
    parser
        .write(tree, &units)
        .map_err(DocumentWriteError::Stream)?;
    parser.close(tree).map_err(DocumentWriteError::Stream)
}

impl Tree {
    /// One-shot `document.write(markup)` on a Tree with no live parser: opens a
    /// fresh [`DocumentStream`] on an empty Document, splices `markup` through
    /// the insertion point, and closes. Scripting is off (so `<script>` content
    /// is captured as text and never executes). For an interactive loop — e.g.
    /// the embedder stops between writes to run queued scripts — hold the
    /// `DocumentStream` directly and call `write`/`close` per chunk.
    ///
    /// # Errors
    /// * [`DocumentWriteError::AfterLoad`] — the Document already has children,
    ///   so a spec-compliant `document.write` would need to call `open()` to
    ///   clear and restart. Chrome logs its "document.write after load" warning
    ///   at this point; this facade leaves the destructive reopen to the
    ///   embedder.
    /// * [`DocumentWriteError::Stream`] — the parser rejected the chunk (for
    ///   example a script with scripting on that the host did not approve).
    pub fn document_write(&mut self, markup: &str) -> Result<(), DocumentWriteError> {
        splice(self, markup.encode_utf16().collect(), false)
    }

    /// `document.writeln(markup)`: the same as [`Self::document_write`] with a
    /// trailing `\n` appended to the code units (CRLF is left to the parser's
    /// newline normalisation).
    ///
    /// # Errors
    /// See [`Self::document_write`] — this method surfaces the same error set.
    pub fn document_writeln(&mut self, markup: &str) -> Result<(), DocumentWriteError> {
        splice(self, markup.encode_utf16().collect(), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sink_rejects_invalid_shadow_mode_even_when_called_directly() {
        let mut tree = empty();
        let parser = DocumentStream::new_with_declarative(&mut tree, false, true).unwrap();
        let host_handle = tree.create_element("div");
        let template_handle = tree.create_element("template");
        tree.set_attribute(template_handle, "shadowrootmode", "invalid");
        tree.append_child(host_handle, template_handle);
        let sink = &parser.tokenizer.sink.inner.sink;
        let host = sink.node(host_handle, None);
        let template = sink.node(template_handle, None);
        *sink.tree.borrow_mut() = Some(tree);
        assert!(!sink.attach_declarative_shadow(&host, &template, &[]));
        assert!(sink.shadow_error.get());
        assert!(sink.templates.borrow().is_empty());
        assert!(sink.shadow_roots.borrow().is_empty());
        sink.tree(|tree| {
            assert!(tree.shadow_root(host_handle).is_none());
            assert_eq!(tree.children(host_handle), vec![template_handle]);
            assert_eq!(
                tree.get_attribute(template_handle, "shadowrootmode"),
                Some("invalid")
            );
        });
    }

    #[test]
    fn document_stream_reparents_formatting_and_fragment_drops_templates() {
        let mut tree = Tree::parse("");
        for child in tree.children(tree.root()) {
            tree.remove_child(tree.root(), child);
        }
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<b><p>one</b>two</p>");
        parser.close(&mut tree).unwrap();
        assert_eq!(
            tree.text_content_utf16(tree.root()),
            "onetwo".encode_utf16().collect::<Vec<_>>()
        );
        let mut tree = Tree::parse("<body><main id=host></main>");
        let host = tree.query_selector("#host").unwrap();
        let filter: FragmentFilter = Rc::new(|tree, node| {
            if tree.local_name(node) == Some("template") {
                FragmentAction::Drop
            } else {
                FragmentAction::Keep
            }
        });
        let mut parser =
            DocumentStream::new_fragment(&mut tree, host, host, None, Some(filter)).unwrap();
        write(
            &mut parser,
            &mut tree,
            "<template><b>hidden</b></template><i>shown</i>",
        );
        parser.close(&mut tree).unwrap();
        assert_eq!(
            tree.text_content_utf16(host),
            "shown".encode_utf16().collect::<Vec<_>>()
        );
    }
    #[test]
    fn fragment_stream_reconstructs_customized_formatting() {
        let mut tree = Tree::parse("<body><main id=host></main>");
        let host = tree.query_selector("#host").unwrap();
        let mut parser = DocumentStream::new_fragment(&mut tree, host, host, None, None).unwrap();
        parser.yield_custom_elements(true);
        let sink = &parser.tokenizer.sink.inner.sink;
        let custom = QualName::new(None, html5ever::ns!(html), "x-first".into());
        let ordinary = QualName::new(None, html5ever::ns!(html), "span".into());
        sink.note_custom_element(&custom, &[]);
        sink.note_custom_element(&ordinary, &[]);
        assert!(
            sink.custom_created.get(),
            "custom discovery stays set until the token ends"
        );
        write(&mut parser, &mut tree, "<b is=x><p>one</b>two</p>");
        while parser.is_paused() {
            parser.write(&mut tree, &[]).unwrap();
        }
        parser.close(&mut tree).unwrap();
        assert_eq!(
            tree.text_content_utf16(host),
            "onetwo".encode_utf16().collect::<Vec<_>>()
        );
    }
    #[test]
    fn fragment_stream_sanitizer_roots_stay_bounded_across_closed_chunks() {
        let mut tree = Tree::parse("<body><main id=host></main>");
        let host = tree.query_selector("#host").unwrap();
        let filter: FragmentFilter = Rc::new(|tree, node| match tree.local_name(node) {
            Some("div") => FragmentAction::Unwrap,
            Some("script") => FragmentAction::Drop,
            _ => FragmentAction::Keep,
        });
        let mut parser =
            DocumentStream::new_fragment(&mut tree, host, host, None, Some(filter)).unwrap();
        for _ in 0..128 {
            write(&mut parser, &mut tree, "<div><script>hidden");
            parser.roots();
            write(&mut parser, &mut tree, "</script><b>x</b></div>");
            assert!(
                parser.roots().len() < 16,
                "closed sanitizer entries must not accumulate parser pins"
            );
        }
        parser.close(&mut tree).unwrap();
        assert_eq!(tree.children(host).len(), 128);
        assert_eq!(tree.text_content_utf16(host), vec![120; 128]);
    }
    #[test]
    fn xml_fragment_scripts_use_null_namespace_without_changing_explicit_creation() {
        let mut tree = Tree::parse("<main id=host></main>");
        let host = tree.query_selector("#host").unwrap();
        let html = "<script xmlns='urn:decl' xml:lang='en' xlink:href='u' data-x='v'>one</script><b id=two>two</b><svg xml:lang='en'><script xml:lang='en'>three</script></svg>";
        tree.set_inner_html(host, html);
        assert_eq!(
            tree.namespace_uri(tree.first_child(host).unwrap()),
            Some("http://www.w3.org/1999/xhtml")
        );
        tree.set_null_fragment_scripts(true);
        tree.set_inner_html(host, html);
        assert_eq!(tree.namespace_uri(tree.first_child(host).unwrap()), None);
        assert_eq!(
            tree.namespace_uri(tree.children(host)[1]),
            Some("http://www.w3.org/1999/xhtml")
        );
        let mut units = html.encode_utf16().collect::<Vec<_>>();
        units.push(0xd800);
        tree.set_inner_html_utf16(host, &units);
        assert_eq!(tree.namespace_uri(tree.first_child(host).unwrap()), None);
        assert_eq!(
            tree.node_value_utf16(tree.last_child(host).unwrap()),
            Some(vec![0xd800])
        );
        let svg = tree.children(host)[2];
        assert_eq!(tree.namespace_uri(tree.first_child(svg).unwrap()), None);
        tree.set_inner_html(host, "");
        let mut stream = DocumentStream::new_fragment(&mut tree, host, host, None, None).unwrap();
        write(&mut stream, &mut tree, html);
        stream.close(&mut tree).unwrap();
        assert_eq!(tree.namespace_uri(tree.first_child(host).unwrap()), None);
        let script = tree.first_child(host).unwrap();
        assert_eq!(
            tree.get_attribute_ns(script, Some("http://www.w3.org/XML/1998/namespace"), "lang"),
            Some("en".to_owned())
        );
        let explicit =
            tree.create_element_namespace(Some("http://www.w3.org/1999/xhtml"), "script");
        assert_eq!(
            tree.namespace_uri(explicit),
            Some("http://www.w3.org/1999/xhtml")
        );
    }
    #[test]
    fn fragment_stream_yields_before_custom_element_children() {
        let mut tree = Tree::parse("<body><main id=host></main>");
        let host = tree.query_selector("#host").unwrap();
        let mut parser = DocumentStream::new_fragment(&mut tree, host, host, None, None).unwrap();
        parser.yield_custom_elements(true);
        write(
            &mut parser,
            &mut tree,
            "<x-review>child</x-review><button is=custom-button>inside</button>",
        );
        assert!(parser.is_paused());
        let first = tree.first_child(host).unwrap();
        assert_eq!(tree.children(first).as_slice(), &[]);
        assert!(parser.take_created().contains(&first));
        assert!(
            matches!(parser.take_mutations().as_slice(), [FragmentMutation::Insert { node, .. }] if *node == first)
        );
        tree.set_attribute(first, "constructed", "yes");
        parser.write(&mut tree, &[]).unwrap();
        assert!(parser.is_paused());
        let button = tree.last_child(host).unwrap();
        assert_eq!(tree.children(button).as_slice(), &[]);
        parser.close(&mut tree).unwrap();
        assert!(!parser.is_paused());
        assert_eq!(tree.get_attribute(first, "constructed"), Some("yes"));
        assert_eq!(
            tree.text_content_utf16(host),
            "childinside".encode_utf16().collect::<Vec<_>>()
        );
    }
    #[test]
    fn fragment_stream_rejects_non_elements_and_stale_contexts() {
        let mut tree = Tree::parse("<body></body>");
        let body = tree.query_selector("body").unwrap();
        let text = tree.create_text_node("context");
        assert!(DocumentStream::new_fragment(&mut tree, text, body, None, None).is_err());
        assert!(DocumentStream::new_fragment(
            &mut tree,
            Handle::from_raw(u32::MAX),
            body,
            None,
            None
        )
        .is_err());
    }
    #[test]
    fn fragment_stream_keeps_nested_template_contents() {
        let mut tree = Tree::parse("<body><main id=host></main>");
        let host = tree.query_selector("#host").unwrap();
        let mut parser = DocumentStream::new_fragment(&mut tree, host, host, None, None).unwrap();
        write(&mut parser, &mut tree, "<template><b>one");
        write(
            &mut parser,
            &mut tree,
            "two</b><template><i>inner</i></template></template>",
        );
        parser.close(&mut tree).unwrap();
        let template = tree.first_child(host).unwrap();
        let contents = tree.first_child(template).unwrap();
        assert_eq!(tree.node_type_id(contents), 11);
        let b = tree.first_child(contents).unwrap();
        assert_eq!(
            tree.text_content_utf16(b),
            "onetwo".encode_utf16().collect::<Vec<_>>()
        );
        let inner = tree.last_child(contents).unwrap();
        let fragment = tree.first_child(inner).unwrap();
        assert_eq!(
            tree.text_content_utf16(fragment),
            "inner".encode_utf16().collect::<Vec<_>>()
        );
    }
    #[test]
    fn fragment_stream_honors_mathml_html_integration_encodings() {
        for encoding in ["text/html", "application/xhtml+xml", "application/xml"] {
            let mut tree = Tree::parse(&format!(
                "<body><math><annotation-xml id=ctx encoding='{encoding}'></annotation-xml></math>"
            ));
            let context = tree.query_selector("#ctx").unwrap();
            let mut parser =
                DocumentStream::new_fragment(&mut tree, context, context, None, None).unwrap();
            write(&mut parser, &mut tree, "<foo>value</foo>");
            parser.close(&mut tree).unwrap();
            let child = tree.first_child(context).unwrap();
            let expected = if encoding == "application/xml" {
                super::super::Namespace::MathMl
            } else {
                super::super::Namespace::Html
            };
            assert_eq!(tree.namespace(child), expected);
        }
    }
    #[test]
    fn fragment_inserted_nodes_drain_once_without_changing_live_content() {
        let mut tree = Tree::parse("<body><main id=host><i id=tail>end</i></main>");
        let host = tree.query_selector("#host").unwrap();
        let tail = tree.query_selector("#tail").unwrap();
        let mut parser =
            DocumentStream::new_fragment(&mut tree, host, host, Some(tail), None).unwrap();
        assert_eq!(parser.take_inserted(), [] as [Handle; 0]);
        write(&mut parser, &mut tree, "<b id=first>one</b>");
        let first = tree.query_selector("#first").unwrap();
        let text = tree.first_child(first).unwrap();
        assert_eq!(parser.take_inserted(), vec![first, text]);
        assert_eq!(parser.take_inserted(), [] as [Handle; 0]);
        write(&mut parser, &mut tree, "<span id=second>two</span>");
        let second = tree.query_selector("#second").unwrap();
        assert_eq!(
            parser.take_inserted(),
            vec![second, tree.first_child(second).unwrap()]
        );
        parser.close(&mut tree).unwrap();
        assert_eq!(parser.take_inserted(), [] as [Handle; 0]);
        assert_eq!(tree.children(host), vec![first, second, tail]);
        assert_eq!(
            tree.text_content_utf16(first),
            "one".encode_utf16().collect::<Vec<_>>()
        );
        assert_eq!(
            tree.text_content_utf16(second),
            "two".encode_utf16().collect::<Vec<_>>()
        );
    }

    #[test]
    fn fragment_stream_preserves_live_nodes_and_split_tokens() {
        let mut tree = Tree::parse("<body><main id=host><i id=tail>end</i></main>");
        let host = tree.query_selector("#host").unwrap();
        let tail = tree.query_selector("#tail").unwrap();
        let mut parser =
            DocumentStream::new_fragment(&mut tree, host, host, Some(tail), None).unwrap();
        write(&mut parser, &mut tree, "<b id=first>one");
        let first = tree.query_selector("#first").unwrap();
        let text = tree.first_child(first).unwrap();
        tree.set_attribute(first, "data-guest", "kept");
        write(&mut parser, &mut tree, "two</b><sp");
        write(&mut parser, &mut tree, "an id=second>three</span>");
        parser.close(&mut tree).unwrap();
        assert_eq!(tree.first_child(host), Some(first));
        assert_eq!(tree.first_child(first), Some(text));
        assert_eq!(tree.get_attribute(first, "data-guest"), Some("kept"));
        assert_eq!(
            tree.text_content_utf16(first),
            "onetwo".encode_utf16().collect::<Vec<_>>()
        );
        assert_eq!(tree.last_child(host), Some(tail));
        assert!(parser.write(&mut tree, &[65]).is_err());
        parser.close(&mut tree).unwrap();
    }
    #[test]
    fn fragment_stream_filter_drops_and_unwraps_across_writes() {
        let mut tree = Tree::parse("<body><main id=host></main>");
        let host = tree.query_selector("#host").unwrap();
        let filter: FragmentFilter = Rc::new(|tree, node| match tree.local_name(node) {
            Some("script") => FragmentAction::Drop,
            Some("div") => FragmentAction::Unwrap,
            _ => FragmentAction::Keep,
        });
        let mut parser =
            DocumentStream::new_fragment(&mut tree, host, host, None, Some(filter)).unwrap();
        write(&mut parser, &mut tree, "<div><b id=kept>one");
        let kept = tree.query_selector("#kept").unwrap();
        write(
            &mut parser,
            &mut tree,
            "two</b><script>bad</script></div><i>end</i>",
        );
        parser.close(&mut tree).unwrap();
        assert_eq!(tree.first_child(host), Some(kept));
        assert_eq!(
            tree.text_content_utf16(host),
            "onetwoend".encode_utf16().collect::<Vec<_>>()
        );
        assert!(tree.query_selector("script").is_none());
    }
    #[test]
    fn declarative_stream_roots_keep_flags_and_drain_once() {
        let mut tree = empty();
        let mut parser = DocumentStream::new_with_declarative(&mut tree, false, true).unwrap();
        write(&mut parser, &mut tree, "<div id=host><template shadowrootmode=OPEN shadowrootclonable shadowrootserializable shadowrootdelegatesfocus shadowrootslotassignment=MANUAL shadowrootreferencetarget=target><b>inside</b></template>light</div><section id=closed><template shadowrootmode=CLOSED>secret</template></section>");
        parser.close(&mut tree).unwrap();
        let roots = parser.take_shadow_roots();
        assert_eq!(roots.len(), 2);
        assert_eq!(roots[0].mode, "open");
        assert!(
            roots[0].clonable
                && roots[0].serializable
                && roots[0].delegates_focus
                && roots[0].manual
        );
        assert_eq!(roots[0].target, Some("target".encode_utf16().collect()));
        assert_eq!(
            tree.shadow_root(tree.query_selector("#host").unwrap()),
            Some(roots[0].root)
        );
        assert_eq!(
            tree.text_content_utf16(roots[0].root),
            "inside".encode_utf16().collect::<Vec<_>>()
        );
        assert_eq!(roots[1].mode, "closed");
        assert!(!roots[1].clonable && !roots[1].serializable && !roots[1].manual);
        assert_eq!(
            tree.text_content_utf16(roots[1].root),
            "secret".encode_utf16().collect::<Vec<_>>()
        );
        assert!(parser.take_shadow_roots().is_empty());
    }

    #[test]
    fn declarative_stream_rejects_bad_hosts_and_modes() {
        for html in [
            "<button><template shadowrootmode=open>",
            "<div><template shadowrootmode=open></template><template shadowrootmode=closed>",
            "<div><template shadowrootmode=invalid>",
        ] {
            let mut tree = empty();
            let mut parser = DocumentStream::new_with_declarative(&mut tree, false, true).unwrap();
            assert!(
                parser
                    .write(&mut tree, &html.encode_utf16().collect::<Vec<_>>())
                    .is_err(),
                "{html}"
            );
            assert_eq!(
                parser.write(&mut tree, &[]),
                Err("document stream is closed")
            );
        }
    }

    fn empty() -> Tree {
        let mut tree = Tree::parse("");
        for node in tree.children(tree.root()) {
            tree.remove_child(tree.root(), node);
        }
        tree
    }
    fn write(parser: &mut DocumentStream, tree: &mut Tree, text: &str) {
        parser
            .write(tree, &text.encode_utf16().collect::<Vec<_>>())
            .unwrap();
    }
    #[test]
    fn successive_writes_preserve_nodes_and_parser_insertion_point() {
        let mut tree = empty();
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<!doctype html><main id=a>one");
        let a = tree.query_selector("#a").unwrap();
        let text = tree.first_child(a).unwrap();
        write(
            &mut parser,
            &mut tree,
            "<span id=b>two</span></main><p id=sp",
        );
        write(&mut parser, &mut tree, "lit>ok</p>");
        parser.close(&mut tree).unwrap();
        assert_eq!(tree.query_selector("#a"), Some(a));
        assert_eq!(tree.first_child(a), Some(text));
        assert_eq!(tree.parent(tree.query_selector("#b").unwrap()), Some(a));
        assert_eq!(
            tree.text_content_utf16(tree.query_selector("#split").unwrap()),
            [111, 107]
        );
        assert_eq!(tree.compat_mode(), "CSS1Compat");
    }
    #[test]
    fn utf16_and_crlf_survive_chunk_boundaries() {
        let mut tree = empty();
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<p id=u>");
        parser.write(&mut tree, &[0xd83d]).unwrap();
        parser.write(&mut tree, &[0xde00, 0xd800, 13]).unwrap();
        parser.write(&mut tree, &[10, 88]).unwrap();
        parser.close(&mut tree).unwrap();
        assert_eq!(
            tree.text_content_utf16(tree.query_selector("#u").unwrap()),
            [0xd83d, 0xde00, 0xd800, 10, 88]
        );
    }
    #[test]
    fn detached_open_element_is_retained_and_guest_changes_survive() {
        let mut tree = empty();
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<main id=a>one");
        let a = tree.query_selector("#a").unwrap();
        tree.remove_child(tree.parent(a).unwrap(), a);
        tree.set_attribute(a, "data-guest", "yes");
        assert!(parser.roots().contains(&a));
        write(&mut parser, &mut tree, "<b>two</b>");
        parser.close(&mut tree).unwrap();
        assert_eq!(tree.get_attribute(a, "data-guest"), Some("yes"));
        assert_eq!(
            tree.text_content_utf16(a),
            "onetwo".encode_utf16().collect::<Vec<_>>()
        );
        assert_eq!(tree.parent(a), None);
    }
    #[test]
    fn rejected_script_does_not_insert_or_discard_existing_tree() {
        let mut tree = empty();
        let mut parser = DocumentStream::new(&mut tree, true).unwrap();
        write(&mut parser, &mut tree, "<p id=before>ok</p>");
        assert!(parser
            .write(
                &mut tree,
                &"<script>bad()</script><p id=after>no</p>"
                    .encode_utf16()
                    .collect::<Vec<_>>()
            )
            .is_err());
        assert!(tree.query_selector("#before").is_some());
        assert!(tree.query_selector("script").is_none());
        assert!(tree.query_selector("#after").is_none());
    }
    #[test]
    fn wrong_tree_and_closed_stream_cannot_reuse_handles() {
        let mut tree = empty();
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<main>one");
        let mut other = empty();
        let before = other.version;
        assert_eq!(
            parser.write(&mut other, &[120]),
            Err("document stream owner changed")
        );
        assert_eq!(
            parser.close(&mut other),
            Err("document stream owner changed")
        );
        assert_eq!(other.version, before);
        parser.close(&mut tree).unwrap();
        parser.close(&mut tree).unwrap();
        assert_eq!(
            parser.write(&mut tree, &[120]),
            Err("document stream is closed")
        );
        assert_eq!(
            tree.text_content_utf16(tree.root()),
            "one".encode_utf16().collect::<Vec<_>>()
        );
    }
    #[test]
    fn adoption_agency_retains_native_element_and_text_handles() {
        let mut tree = empty();
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<body><b id=format><p id=moved>one");
        let parent = tree.query_selector("#format").unwrap();
        let moved = tree.query_selector("#moved").unwrap();
        let text = tree.first_child(moved).unwrap();
        write(&mut parser, &mut tree, "</b>two");
        assert_eq!(tree.query_selector("#moved"), Some(moved));
        assert!(tree.parent(text).is_some());
        assert_ne!(tree.parent(moved), Some(parent));
        parser.close(&mut tree).unwrap();
    }
    #[test]
    fn constructor_rejects_existing_content_without_mutation() {
        let mut tree = Tree::parse("<p>keep");
        let version = tree.version;
        let root = tree.first_child(tree.root());
        assert!(matches!(
            DocumentStream::new(&mut tree, false),
            Err("document stream requires an empty Document")
        ));
        assert_eq!(tree.version, version);
        assert_eq!(tree.first_child(tree.root()), root);
    }
    #[test]
    fn foster_text_merges_without_replacing_prior_text() {
        let mut tree = empty();
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<body>A<table id=t>B");
        let body = tree.query_selector("body").unwrap();
        let text = tree.first_child(body).unwrap();
        write(&mut parser, &mut tree, "C<tr><td>x");
        parser.close(&mut tree).unwrap();
        assert_eq!(tree.first_child(body), Some(text));
        assert_eq!(
            tree.node_value_utf16(text).unwrap(),
            "ABC".encode_utf16().collect::<Vec<_>>()
        );
        assert_eq!(tree.parent(tree.query_selector("#t").unwrap()), Some(body));
    }
    #[test]
    fn detached_table_fosters_into_previous_open_element() {
        let mut tree = empty();
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<body><table id=t>");
        let table = tree.query_selector("#t").unwrap();
        let body = tree.parent(table).unwrap();
        tree.remove_child(body, table);
        write(&mut parser, &mut tree, "<b id=f>Y</b>");
        parser.close(&mut tree).unwrap();
        assert_eq!(tree.parent(tree.query_selector("#f").unwrap()), Some(body));
        assert_eq!(tree.parent(table), None);
    }
    #[test]
    fn duplicate_root_attributes_merge_only_missing_names() {
        let mut tree = empty();
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<!doctype html><html lang=first><body class=keep><html lang=second dir=rtl><body class=drop id=merged>");
        parser.close(&mut tree).unwrap();
        let html = tree.query_selector("html").unwrap();
        let body = tree.query_selector("body").unwrap();
        assert_eq!(tree.get_attribute(html, "lang"), Some("first"));
        assert_eq!(tree.get_attribute(html, "dir"), Some("rtl"));
        assert_eq!(tree.get_attribute(body, "class"), Some("keep"));
        assert_eq!(tree.get_attribute(body, "id"), Some("merged"));
    }
    #[test]
    fn foreign_content_namespaces_comments_and_instructions_survive_chunks() {
        let mut tree = empty();
        tree.set_processing_instructions(true);
        let mut parser = DocumentStream::new(&mut tree, false).unwrap();
        write(&mut parser, &mut tree, "<?a");
        write(&mut parser, &mut tree, " x?><!--note--><svg><use id=u xlink:href='#x'/><![CDATA[A]]></svg><math><mi id=math>x</mi></math><p id=html>x</p>");
        parser.close(&mut tree).unwrap();
        let nodes = tree.children(tree.root());
        assert_eq!(tree.node_type_id(nodes[0]), 7);
        assert_eq!(tree.node_value_utf16(nodes[0]).unwrap(), vec![120]);
        assert_eq!(tree.node_type_id(nodes[1]), 8);
        let use_node = tree.query_selector("#u").unwrap();
        assert_eq!(
            tree.get_attribute_ns_units(
                use_node,
                Some(
                    &"http://www.w3.org/1999/xlink"
                        .encode_utf16()
                        .collect::<Vec<_>>()
                ),
                &"href".encode_utf16().collect::<Vec<_>>()
            ),
            Some(vec![35, 120])
        );
        assert_eq!(
            tree.text_content_utf16(tree.query_selector("#html").unwrap()),
            vec![120]
        );
    }
    #[test]
    fn document_write_facade_opens_fresh_document_and_splices_markup() {
        let mut tree = empty();
        tree.document_write("<!doctype html><p id=a>hello</p>")
            .unwrap();
        assert_eq!(
            tree.text_content_utf16(tree.query_selector("#a").unwrap()),
            "hello".encode_utf16().collect::<Vec<_>>()
        );
        assert_eq!(tree.compat_mode(), "CSS1Compat");
    }
    #[test]
    fn document_writeln_appends_one_newline_before_close() {
        let mut tree = empty();
        tree.document_writeln("<p id=a>line").unwrap();
        assert_eq!(
            tree.text_content_utf16(tree.query_selector("#a").unwrap()),
            "line\n".encode_utf16().collect::<Vec<_>>()
        );
    }
    #[test]
    fn document_write_refuses_after_load_without_mutating_tree() {
        let mut tree = Tree::parse("<!doctype html><body><p id=before>first</p></body>");
        let before = tree.query_selector("#before").unwrap();
        let version = tree.version;
        let error = tree.document_write("<p id=after>second</p>").unwrap_err();
        assert_eq!(error, DocumentWriteError::AfterLoad);
        assert_eq!(tree.version, version);
        assert_eq!(tree.query_selector("#before"), Some(before));
        assert!(tree.query_selector("#after").is_none());
        let writeln_error = tree.document_writeln("<p id=after>second</p>").unwrap_err();
        assert_eq!(writeln_error, DocumentWriteError::AfterLoad);
        assert!(tree.query_selector("#after").is_none());
    }
    #[test]
    fn document_write_error_display_covers_each_variant() {
        assert!(format!("{}", DocumentWriteError::AfterLoad).contains("after the document"));
        assert_eq!(
            format!("{}", DocumentWriteError::Stream("boom")),
            "document stream rejected the write: boom"
        );
    }
    #[test]
    fn document_write_facade_rejects_a_declarative_shadow_violation() {
        let mut tree = empty();
        // `DocumentStream::new` defaults to declarative=false, which rejects a
        // `<template shadowrootmode>`. The error bubbles through the facade as
        // `DocumentWriteError::Stream(...)`, leaving `AfterLoad` strictly for
        // the fully-loaded case.
        let error = tree
            .document_write("<div><template shadowrootmode=open></template></div>")
            .unwrap_err();
        assert!(matches!(error, DocumentWriteError::Stream(_)));
    }
    #[test]
    fn unsupported_construction_boundaries_retire_stream() {
        for token in ["<template>", "<x-widget>", "<button is=custom>"] {
            let mut tree = empty();
            let mut parser = DocumentStream::new(&mut tree, false).unwrap();
            assert!(parser
                .write(&mut tree, &token.encode_utf16().collect::<Vec<_>>())
                .is_err());
            assert_eq!(
                parser.write(&mut tree, &[120]),
                Err("document stream is closed")
            );
        }
    }
}
