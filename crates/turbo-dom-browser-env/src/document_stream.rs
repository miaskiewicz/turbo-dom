//! Guest document streams. Parser state belongs to the genuine native document.
use super::*;
use turbo_dom_parser::rtdom::tree::DocumentStream;
#[derive(Default)]
pub(super) struct State {
    parser: Option<DocumentStream>,
    generation: u64,
    phase: u8,
    active: bool,
    host_phase: Option<u8>,
}
impl State {
    pub(super) fn roots(&self) -> Vec<Handle> {
        self.parser
            .as_ref()
            .map_or_else(Vec::new, DocumentStream::roots)
    }
}
fn key<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Private> {
    let name = v8::String::new(scope, "turbo.document-stream.helpers").unwrap();
    v8::Private::for_api(scope, Some(name))
}
fn helper<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    doc: v8::Local<'s, v8::Object>,
    operation: &str,
    extra: v8::Local<'s, v8::Value>,
) -> Option<v8::Local<'s, v8::Value>> {
    let context = doc.get_creation_context(scope)?;
    let scope = &mut v8::ContextScope::new(scope, context);
    let global = context.global(scope);
    let key = key(scope);
    let function = v8::Local::<v8::Function>::try_from(global.get_private(scope, key)?).ok()?;
    let operation = v8::String::new(scope, operation)?;
    let receiver = v8::undefined(scope);
    function.call(
        scope,
        receiver.into(),
        &[operation.into(), doc.into(), extra],
    )
}
#[cfg(feature = "host-internals")]
pub(super) fn seed_host_location<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    doc: v8::Local<'s, v8::Object>,
    url: &str,
) -> bool {
    if scope.is_execution_terminating()
        || doc.get_creation_context(scope) != Some(scope.get_current_context())
    {
        return false;
    }
    let context = scope.get_current_context();
    if context.get_slot::<HostLocationSeeded>().is_some() {
        return false;
    }
    let Some(name) = v8::String::new(scope, "turbo-dom.ownership.window-document") else {
        return false;
    };
    let key = v8::Private::for_api(scope, Some(name));
    let Some(current) = context.global(scope).get_private(scope, key) else {
        return false;
    };
    if !current.strict_equals(doc.into()) {
        return false;
    }
    let _owner = DomScope::for_object(scope, doc);
    let Some(root) = handle_of(scope, doc) else {
        return false;
    };
    if with_tree(|tree| tree.root() == root && tree.node_type_id(root) == 9) != Some(true)
        || !frame_identity::document_live(DOM_ID.with(std::cell::Cell::get))
    {
        return false;
    }
    let Ok(url) = url::Url::parse(url) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return false;
    }
    let Some(json) = v8::String::new(scope, &url_components_json(&url)) else {
        return false;
    };
    let Some(value) = v8::json::parse(scope, json) else {
        return false;
    };
    if !helper(scope, doc, "seedHostLocation", value).is_some_and(|result| result.is_true()) {
        return false;
    }
    event_handlers::initialize_document_urls(url.as_str(), url.as_str());
    context.set_slot(std::rc::Rc::new(HostLocationSeeded));
    true
}

#[cfg(feature = "host-internals")]
struct HostLocationSeeded;

fn owner_state() -> Option<std::rc::Rc<RefCell<State>>> {
    DOM.with(|dom| dom.borrow().as_ref().map(|dom| dom.document_stream.clone()))
}
pub(super) fn retire() {
    if let Some(state) = owner_state() {
        let mut state = state.borrow_mut();
        state.parser = None;
        state.generation += 1;
        state.active = false;
        state.phase = 0;
        state.host_phase = None;
    }
}
/// A host parser owns this document generation until completion or retirement.
#[derive(Clone, Copy)]
pub struct HostParserToken {
    owner: u64,
    serial: u64,
    generation: u64,
    root: Handle,
    _thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

/// Start a host parser lifecycle on a genuine, inactive document.
pub fn begin_host_parser(
    scope: &mut v8::PinScope,
    doc: v8::Local<v8::Object>,
) -> Option<HostParserToken> {
    let _owner = DomScope::for_object(scope, doc);
    let root = handle_of(scope, doc)?;
    if with_tree(|tree| tree.root() == root && tree.node_type_id(root) == 9) != Some(true) {
        return None;
    }
    let owner = DOM_ID.with(std::cell::Cell::get);
    if !frame_identity::document_live(owner) {
        return None;
    }
    let serial = with_dom_state(owner, |state| state.serial)?;
    let state = owner_state()?;
    let mut state = state.borrow_mut();
    if state.active || state.host_phase.is_some() {
        return None;
    }
    state.generation = state.generation.checked_add(1)?;
    state.host_phase = Some(1);
    Some(HostParserToken {
        owner,
        serial,
        generation: state.generation,
        root,
        _thread: std::marker::PhantomData,
    })
}

/// Check a host parser token without consulting guest properties.
pub fn host_parser_is_current(
    scope: &mut v8::PinScope,
    doc: v8::Local<v8::Object>,
    token: HostParserToken,
) -> bool {
    let _owner = DomScope::for_object(scope, doc);
    if DOM_ID.with(std::cell::Cell::get) != token.owner
        || handle_of(scope, doc) != Some(token.root)
        || with_dom_state(token.owner, |state| state.serial) != Some(token.serial)
        || !frame_identity::document_live(token.owner)
        || with_tree(|tree| tree.root() == token.root && tree.node_type_id(token.root) == 9)
            != Some(true)
    {
        return false;
    }
    owner_state().is_some_and(|state| {
        let state = state.borrow();
        !state.active && state.generation == token.generation && state.host_phase.is_some()
    })
}

/// Advance the current host parser from loading to interactive, then complete.
pub fn advance_host_parser(
    scope: &mut v8::PinScope,
    doc: v8::Local<v8::Object>,
    token: HostParserToken,
    complete: bool,
) -> bool {
    if !host_parser_is_current(scope, doc, token) {
        return false;
    }
    let _owner = DomScope::enter(token.owner);
    let Some(state) = owner_state() else {
        return false;
    };
    let mut state = state.borrow_mut();
    let (expected, next) = if complete { (2, 0) } else { (1, 2) };
    if state.host_phase != Some(expected) {
        return false;
    }
    state.host_phase = Some(next);
    true
}

pub(super) const ADOPTION_UNSUPPORTED: &str =
    "Cross-document adoption of an active parser node is not supported";
pub(super) fn check_adoption(root: Handle) -> Result<(), &'static str> {
    let roots = owner_state()
        .map(|state| state.borrow().roots())
        .unwrap_or_default();
    if with_tree(|tree| {
        stream_nodes(tree, root)
            .iter()
            .any(|node| roots.contains(node))
    }) == Some(true)
    {
        return Err(ADOPTION_UNSUPPORTED);
    }
    Ok(())
}
#[cfg(any(test, feature = "host-internals"))]
pub(super) fn register_readiness<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    doc: v8::Local<'s, v8::Object>,
) -> Result<(), &'static str> {
    let _owner = DomScope::for_object(scope, doc);
    let root = handle_of(scope, doc).ok_or("Illegal invocation")?;
    if with_tree(|tree| tree.root() == root && tree.node_type_id(root) == 9) != Some(true) {
        return Err("A native Document is required");
    }
    let empty = v8::undefined(scope);
    if helper(scope, doc, "registerReady", empty.into()).is_some_and(|result| result.is_true()) {
        Ok(())
    } else {
        Err("A configurable host readyState descriptor is required")
    }
}
fn stream_nodes(tree: &Tree, root: Handle) -> Vec<Handle> {
    let mut nodes = Vec::new();
    let mut pending = vec![root];
    let mut seen = std::collections::HashSet::new();
    while let Some(node) = pending.pop() {
        if !seen.insert(node) {
            continue;
        }
        nodes.push(node);
        pending.extend(tree.children(node));
        if let Some(shadow) = tree.shadow_root(node) {
            pending.push(shadow);
        }
    }
    nodes
}
fn open<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    doc: v8::Local<'s, v8::Object>,
    root: Handle,
) -> Option<()> {
    retire();
    let nodes = with_tree(|tree| stream_nodes(tree, root))?;
    for node in &nodes {
        let wrapped = wrap(scope, *node);
        let list = v8::Array::new_with_elements(scope, &[wrapped.into()]);
        helper(scope, wrapped, "clear", list.into())?;
    }
    clear_listeners(scope, &nodes);
    event_handlers::erase_for_document_open(&nodes);
    let children = with_tree(|tree| tree.children(root))?;
    if !dom_mutations::insert(scope, root, &[], None, &children) {
        return None;
    }
    let state = owner_state()?;
    let scripting = DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .is_some_and(|dom| dom.browsing_context)
    });
    let declarative = scripting || dom_implementation::allows_declarative(scope, doc);
    let parser =
        with_tree_mut(|tree| DocumentStream::new_with_declarative(tree, scripting, declarative))?;
    let parser = match parser {
        Ok(parser) => parser,
        Err(message) => {
            throw_dom_error(scope, "InvalidStateError", message);
            return None;
        }
    };
    {
        let mut state = state.borrow_mut();
        state.parser = Some(parser);
        state.generation += 1;
        state.phase = 1;
        state.active = true;
    }
    Some(())
}
fn clear_listeners(scope: &mut v8::PinScope, nodes: &[Handle]) {
    let mut removed = Vec::new();
    LISTENERS.with(|listeners| {
        listeners.borrow_mut().retain(|(node, _), entries| {
            if nodes.contains(node) {
                removed.append(entries);
                false
            } else {
                true
            }
        });
    });
    for listener in removed {
        listener.removed.set(true);
        event_listeners::detach(scope, &listener);
    }
}
fn feed<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    doc: v8::Local<'s, v8::Object>,
    root: Handle,
    units: &[u16],
    close: bool,
) -> Option<v8::Local<'s, v8::Value>> {
    let state = owner_state()?;
    if state.borrow().parser.is_none() {
        if close {
            return Some(v8::undefined(scope).into());
        }
        open(scope, doc, root)?;
    }
    let generation = state.borrow().generation;
    range_live::prepare_parser(scope);
    let result = with_tree_mut(|tree| {
        let mut state = state.borrow_mut();
        let parser = state.parser.as_mut().unwrap();
        let result = if close {
            parser.close(tree)
        } else {
            parser.write(tree, units)
        };
        (result, parser.take_shadow_roots())
    })?;
    let (result, roots) = result;
    shadow_html::register_stream(scope, roots);
    if close || result.is_err() {
        state.borrow_mut().parser = None;
    }
    if result.is_err() {
        state.borrow_mut().phase = 0;
    }
    range_live::refresh_parser_records(scope);
    form_checked_state::parsed(root);
    let script_states = with_tree(|tree| script_state::initial(tree))?;
    DOM.with(|dom| {
        if let Some(dom) = dom.borrow_mut().as_mut() {
            for (node, state) in script_states {
                dom.scripts.entry(node).or_insert(state);
            }
        }
    });
    if DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .is_some_and(|dom| !dom.browsing_context)
    }) {
        script_state::initialize_inert();
    }
    mutation_observers::flush(scope);
    if let Err(message) = result {
        throw_dom_error(scope, "NotSupportedError", message);
        return None;
    }
    if close {
        let generation = v8::Number::new(scope, generation as f64);
        return helper(scope, doc, "close", generation.into());
    }
    Some(v8::undefined(scope).into())
}
pub(super) fn focus_parent_frame<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    frame_identity::parent_frame(scope, document)
}
pub(super) fn focus_child_document<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    frame: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    frame_identity::child_document(scope, frame)
}

#[cfg(test)]
thread_local! {
    pub(super) static CAPTURE_FAILED_FILE_FRAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(super) static FAILED_FILE_FRAME: RefCell<Option<v8::Global<v8::Object>>> = const { RefCell::new(None) };
    pub(super) static CAPTURE_FILE_FRAME_INIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
#[cfg(test)]
fn capture_file_frame_and_terminate<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    if let Ok(document) = v8::Local::<v8::Object>::try_from(args.get(0)) {
        FAILED_FILE_FRAME.with(|slot| *slot.borrow_mut() = Some(v8::Global::new(scope, document)));
    }
    scope.terminate_execution();
}

/// A decoded response for a same-origin frame navigation owned by the embedder.
#[cfg(feature = "host-internals")]
pub struct FrameDocument {
    pub source: String,
    pub mime_type: String,
    pub encoding: String,
}
/// The host must authorize the request and return the actual response bytes and MIME.
#[cfg(feature = "host-internals")]
pub type FrameDocumentLoader = fn(&str) -> Option<FrameDocument>;
#[cfg(feature = "host-internals")]
struct FrameLoader(FrameDocumentLoader);
#[cfg(feature = "host-internals")]
pub fn set_frame_document_loader(
    context: v8::Local<v8::Context>,
    loader: Option<FrameDocumentLoader>,
) {
    if let Some(loader) = loader {
        context.set_slot(std::rc::Rc::new(FrameLoader(loader)));
    } else {
        context.remove_slot::<FrameLoader>();
    }
}
#[cfg(feature = "host-internals")]
fn frame_response(
    parent: v8::Local<v8::Context>,
    handle: Handle,
) -> Result<Option<(FrameDocument, String)>, ()> {
    let Some(loader) = parent.get_slot::<FrameLoader>() else {
        return Ok(None);
    };
    let source = with_tree(|tree| tree.get_attribute(handle, "src").map(str::to_owned))
        .flatten()
        .unwrap_or_default();
    if source.is_empty() || source == "about:blank" {
        return Ok(None);
    }
    let base = url::Url::parse(&document_base::url()).map_err(|_| ())?;
    let url = base.join(&source).map_err(|_| ())?;
    let document = url::Url::parse(&event_handlers::document_url()).map_err(|_| ())?;
    if !matches!(url.scheme(), "http" | "https") || url.origin() != document.origin() {
        return Err(());
    }
    let response = (loader.0)(url.as_str()).ok_or(())?;
    if !matches!(
        response.mime_type.as_str(),
        "text/html" | "application/xml" | "application/xhtml+xml" | "image/svg+xml"
    ) {
        return Err(());
    }
    Ok(Some((response, url.to_string())))
}
fn frame<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    value: v8::Local<'s, v8::Value>,
) -> Option<v8::Local<'s, v8::Value>> {
    let frame = v8::Local::<v8::Object>::try_from(value).ok()?;
    let _owner = DomScope::for_object(scope, frame);
    let handle = handle_of(scope, frame)?;
    if with_tree(|tree| {
        tree.local_name(handle) == Some("iframe")
            && tree.namespace(handle) == turbo_dom_parser::rtdom::tree::Namespace::Html
    }) != Some(true)
    {
        return None;
    }
    let owner_id = DOM_ID.with(std::cell::Cell::get);
    let parent = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&owner_id)
            .and_then(|context| context.to_local(scope))
    })?;
    #[cfg(feature = "host-internals")]
    let response = frame_response(parent, handle).ok()?;
    let inherit_file_host = parent
        .get_slot::<blob_file_host::StandaloneFileHost>()
        .is_some();
    let context = v8::Context::new(scope, Default::default());
    context.set_security_token(parent.get_security_token(scope));
    // Resolve the genuine owning document, not the getter's lexical realm or page properties.
    inherit_dom_conformance(parent, context);
    {
        let scope = &mut v8::ContextScope::new(scope, context);
        #[cfg(feature = "host-internals")]
        if let Some((response, _)) = &response {
            if inherit_file_host {
                return None;
            }
            if response.mime_type == "text/html" {
                install_independent_html(scope, &response.source);
            } else {
                install_independent_xml(
                    scope,
                    &response.source,
                    &response.mime_type,
                    &response.encoding,
                )
                .ok()?;
            }
        }
        #[cfg(feature = "host-internals")]
        let host_loaded = response.is_some();
        #[cfg(not(feature = "host-internals"))]
        let host_loaded = false;
        let srcdoc_units: Option<Vec<u16>> = if host_loaded {
            None
        } else {
            with_tree(|tree| {
                tree.get_attribute(handle, "srcdoc")
                    .map(|s| s.encode_utf16().collect::<Vec<u16>>())
            })
            .flatten()
        };
        if let Some(units) = srcdoc_units.as_deref() {
            install_independent_tree(
                scope,
                Tree::parse_srcdoc_utf16_with_options(units, LIVE_HTML_PARSE_OPTIONS),
            );
        }
        let loaded = host_loaded || srcdoc_units.is_some();
        if !loaded && inherit_file_host {
            install_independent_tree_mode(
                scope,
                Tree::parse_with_processing_instructions("<html><head></head><body></body></html>"),
                false,
            );
        } else if !loaded {
            install_independent_html(scope, "<html><head></head><body></body></html>");
        }
        let child_id = context.get_slot::<DomContextId>()?.0;
        if scope.is_execution_terminating() || SETUP_TERMINATED.with(std::cell::Cell::get) {
            return None;
        }
        let _child_owner = DomScope::enter(child_id);
        if inherit_file_host {
            if !install_blob_file_form_data_host(scope) {
                #[cfg(test)]
                if CAPTURE_FAILED_FILE_FRAME.with(|flag| flag.replace(false)) {
                    if let Some(root) = with_tree(|tree| tree.root()) {
                        let document = wrap(scope, root);
                        FAILED_FILE_FRAME.with(|slot| {
                            *slot.borrow_mut() = Some(v8::Global::new(scope, document))
                        });
                    }
                }
                return None;
            }
            #[cfg(test)]
            if CAPTURE_FILE_FRAME_INIT.with(|flag| flag.replace(false)) {
                let name = v8::String::new(scope, "__testCaptureFileFrame")?;
                let function = v8::Function::new(scope, capture_file_frame_and_terminate)?;
                context
                    .global(scope)
                    .set(scope, name.into(), function.into())?;
            }
            run_init_scripts(scope);
            if scope.is_execution_terminating() || SETUP_TERMINATED.with(std::cell::Cell::get) {
                return None;
            }
        }
        let document = wrap(
            scope,
            with_tree(|tree| tree.root()).expect("installed frame"),
        );
        let child_window = context.global(scope);
        frame_identity::bind_child(scope, frame, document, child_window)?;
        #[cfg(feature = "host-internals")]
        if let Some((_, url)) = &response {
            if !seed_host_location(scope, document, url) {
                return None;
            }
        }
        #[cfg(feature = "host-internals")]
        if let Some(loader) = parent.get_slot::<FrameLoader>() {
            set_frame_document_loader(context, Some(loader.0));
        }
    }
    if scope.is_execution_terminating() {
        return None;
    }
    Some(context.global(scope).into())
}
fn invoke<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
) -> Option<v8::Local<'s, v8::Value>> {
    let operation = args.get(0).to_rust_string_lossy(scope);
    if operation == "isdocument" {
        let valid = v8::Local::<v8::Object>::try_from(args.get(1))
            .ok()
            .is_some_and(|doc| {
                let _owner = DomScope::for_object(scope, doc);
                handle_of(scope, doc).is_some_and(|node| {
                    with_tree(|tree| tree.root() == node && tree.node_type_id(node) == 9)
                        == Some(true)
                })
            });
        return Some(v8::Boolean::new(scope, valid).into());
    }
    if operation == "frame" {
        return frame(scope, args.get(1));
    }
    if operation == "register" {
        let callback = v8::Local::<v8::Function>::try_from(args.get(1)).ok()?;
        let context = callback.get_creation_context(scope)?;
        let global = context.global(scope);
        let key = key(scope);
        global.set_private(scope, key, callback.into())?;
        return Some(v8::undefined(scope).into());
    }
    let doc = v8::Local::<v8::Object>::try_from(args.get(1)).ok()?;
    let _owner = DomScope::for_object(scope, doc);
    let root = handle_of(scope, doc)?;
    if with_tree(|tree| tree.root() == root && tree.node_type_id(root) == 9) != Some(true) {
        return None;
    }
    let state = owner_state()?;
    match operation.as_str() {
        "check" => return Some(v8::undefined(scope).into()),
        "seedframe" => {
            let url = v8::Local::<v8::Object>::try_from(args.get(2)).ok()?;
            let href = get_prop(scope, url, "href")?;
            dom_implementation::seed_url(scope, doc, href)?;
            return helper(scope, doc, "seedLocation", url.into());
        }
        "event" => {
            let context = doc.get_creation_context(scope)?;
            let scope = &mut v8::ContextScope::new(scope, context);
            let target = if args.get(3).is_true() {
                context.global(scope)
            } else {
                doc
            };
            let event = v8::Local::<v8::Object>::try_from(args.get(2)).ok()?;
            dispatch_host_event(scope, event, target);
            return Some(v8::undefined(scope).into());
        }
        "trusted" => {
            let input = args.get(2);
            if !trusted_types::is_trusted(scope, input, "TrustedHTML") {
                return Some(v8::undefined(scope).into());
            }
            let units = trusted_types::units(
                scope,
                doc,
                input,
                "TrustedHTML",
                "Document write",
                "",
                false,
            )?;
            return Some(unit_string(scope, &units).into());
        }
        "ready" => {
            let phase = {
                let state = state.borrow();
                if state.active {
                    Some(state.phase)
                } else {
                    state.host_phase
                }
            };
            let Some(phase) = phase else {
                return Some(v8::undefined(scope).into());
            };
            return v8::String::new(
                scope,
                match phase {
                    1 => "loading",
                    2 => "interactive",
                    _ => "complete",
                },
            )
            .map(Into::into);
        }
        "phase" => {
            let generation = args.get(2).number_value(scope)? as u64;
            let accepted = state.borrow().generation == generation;
            if accepted {
                state.borrow_mut().phase = args.get(3).uint32_value(scope)? as u8;
            }
            return Some(v8::Boolean::new(scope, accepted).into());
        }
        _ => {}
    }
    if operation != "write" && dom_implementation::is_xml_document(scope, doc) {
        throw_dom_error(
            scope,
            "InvalidStateError",
            "Only HTML documents support document streams",
        );
        return None;
    }
    match operation.as_str() {
        "open" => {
            open(scope, doc, root)?;
            Some(doc.into())
        }
        "write" => {
            let newline = args.get(4).is_true();
            let mut units = if args.get(3).is_true() {
                let text = v8::Local::<v8::String>::try_from(args.get(2)).ok()?;
                string_code_units(scope, text)
            } else {
                let sink = if newline {
                    "Document writeln"
                } else {
                    "Document write"
                };
                trusted_types::units(
                    scope,
                    doc,
                    args.get(2),
                    "TrustedHTML",
                    sink,
                    "Failed to execute 'write' on 'Document': ",
                    false,
                )?
            };
            if dom_implementation::is_xml_document(scope, doc) {
                throw_dom_error(
                    scope,
                    "InvalidStateError",
                    "Only HTML documents support document streams",
                );
                return None;
            }
            if newline {
                units.push(10);
            }
            if handle_of(scope, doc) != Some(root) {
                return None;
            }
            feed(scope, doc, root, &units, false)
        }
        "close" => feed(scope, doc, root, &[], true),
        _ => None,
    }
}
fn dispatch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    v8::tc_scope!(let scope, scope);
    if let Some(value) = invoke(scope, &args) {
        rv.set(value);
    } else if scope.has_caught() {
        scope.rethrow();
    } else if !scope.is_execution_terminating() {
        let message = v8::String::new(scope, "Illegal invocation").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        scope.rethrow();
    }
}
pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__documentStreamNative", dispatch);
    run_js(scope, include_str!("document_stream.js"));
}

#[cfg(all(test, feature = "host-internals"))]
mod frame_loader_policy_tests {
    use super::*;
    thread_local! { static REQUESTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
    fn response(_: &str) -> Option<FrameDocument> {
        REQUESTS.with(|count| count.set(count.get() + 1));
        Some(FrameDocument {
            source: "<!doctype html><body>loaded</body>".into(),
            mime_type: "text/html".into(),
            encoding: "utf-8".into(),
        })
    }
    #[test]
    fn cross_origin_base_cannot_delegate_frame_authority() {
        tests::init_v8();
        let isolate = &mut tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html_checked(scope, "<!doctype html><head><base href='https://foreign.test/assets/'></head><body><iframe src='child.html'></iframe></body>");
        let key = v8::String::new(scope, "document").unwrap();
        let document = context.global(scope).get(scope, key.into()).unwrap();
        let document = v8::Local::<v8::Object>::try_from(document).unwrap();
        let _owner = DomScope::for_object(scope, document);
        assert!(seed_host_location(
            scope,
            document,
            "https://owner.test/page.html"
        ));
        REQUESTS.with(|count| count.set(0));
        set_frame_document_loader(context, Some(response));
        let frame = with_tree(|tree| tree.query_selector("iframe"))
            .flatten()
            .unwrap();
        assert!(frame_response(context, frame).is_err());
        assert_eq!(REQUESTS.with(std::cell::Cell::get), 0);
        let source = v8::String::new(scope, "document.querySelector('iframe').setAttribute('src','https://owner.test/explicit.html')").unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let (_, url) = frame_response(context, frame).unwrap().unwrap();
        assert_eq!(url, "https://owner.test/explicit.html");
        assert_eq!(REQUESTS.with(std::cell::Cell::get), 1);
        set_frame_document_loader(context, None);
        reset();
    }
}
