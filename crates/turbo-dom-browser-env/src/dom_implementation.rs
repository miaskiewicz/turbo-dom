//! Genuine independent-document factories. All identities belong to native Tree
//! nodes; implementation receivers and metadata stay in private interface records.
use super::*;

struct RealmPrototypes(v8::Weak<v8::Function>);
fn_slots!([RealmPrototypes]);

fn key<'s>(scope: &mut v8::PinScope<'s, '_>, name: &str) -> Option<v8::Local<'s, v8::String>> {
    v8::String::new(scope, name)
}
fn field<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    record: v8::Local<'s, v8::Object>,
    name: &str,
) -> Option<v8::Local<'s, v8::Value>> {
    let name = key(scope, name)?;
    if record.has_own_property(scope, name.into()) != Some(true) {
        return None;
    }
    record.get(scope, name.into())
}
fn put(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    name: &str,
    value: v8::Local<v8::Value>,
) -> Option<()> {
    let name = key(scope, name)?;
    (record.create_data_property(scope, name.into(), value) == Some(true)).then_some(())
}
fn record<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    collection_records::get(scope, object)
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
}
fn null_record<'s>(scope: &mut v8::PinScope<'s, '_>) -> Option<v8::Local<'s, v8::Object>> {
    let object = v8::Object::new(scope);
    let null = v8::null(scope);
    (object.set_prototype(scope, null.into()) == Some(true)).then_some(object)
}
pub(super) fn seed_url<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    url: v8::Local<'s, v8::Value>,
) -> Option<()> {
    let state = record(scope, document).or_else(|| null_record(scope))?;
    put(scope, state, "nativeUrl", url)?;
    collection_records::set(scope, document, state.into()).then_some(())
}
pub(super) fn seed_declarative<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> Option<()> {
    let state = record(scope, document).or_else(|| null_record(scope))?;
    let yes = v8::Boolean::new(scope, true);
    put(scope, state, "allowDeclarativeStream", yes.into())?;
    collection_records::set(scope, document, state.into()).then_some(())
}
pub(super) fn allows_declarative<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> bool {
    record(scope, document)
        .and_then(|state| field(scope, state, "allowDeclarativeStream"))
        .is_some_and(|value| value.is_true())
}
pub(super) fn seed_clone_prototype<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    prototype: v8::Local<'s, v8::Value>,
) -> Option<()> {
    let state = record(scope, document).or_else(|| null_record(scope))?;
    put(scope, state, "nativeClonePrototype", prototype)?;
    collection_records::set(scope, document, state.into()).then_some(())
}
pub(super) fn clone_prototype<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    record(scope, document).and_then(|state| field(scope, state, "nativeClonePrototype"))
}
fn document<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    implementation: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    let record = record(scope, implementation)?;
    let kind = field(scope, record, "kind")?;
    if !kind.is_string() || kind.to_rust_string_lossy(scope) != "DOMImplementation" {
        return None;
    }
    field(scope, record, "document")?.to_object(scope)
}
pub(crate) fn is_xml_document<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> bool {
    record(scope, document)
        .and_then(|record| field(scope, record, "nativeContentType"))
        .is_some_and(|value| value.is_string() && value.to_rust_string_lossy(scope) != "text/html")
}
pub(crate) fn default_element_namespace<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> Option<&'static str> {
    let xhtml = record(scope, document)
        .and_then(|record| field(scope, record, "nativeContentType"))
        .is_some_and(|value| {
            value.is_string() && value.to_rust_string_lossy(scope) == "application/xhtml+xml"
        });
    xhtml.then_some("http://www.w3.org/1999/xhtml")
}
fn initializer_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> Option<v8::Local<'s, v8::Private>> {
    let name = key(scope, "turbo.native.inert-document.initializer")?;
    Some(v8::Private::for_api(scope, Some(name)))
}
pub fn set_initializer(scope: &mut v8::PinScope, function: v8::Local<v8::Function>) -> bool {
    // Shared embedder ops can execute in their own creation realm. The trusted
    // initializer belongs to the document realm that created the callback.
    let Some(owner) = function.get_creation_context(scope) else {
        return false;
    };
    let global = owner.global(scope);
    initializer_key(scope)
        .is_some_and(|key| global.set_private(scope, key, function.into()) == Some(true))
}
pub(super) fn initialize<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    doc: v8::Local<'s, v8::Object>,
    content_type: &str,
) -> Option<()> {
    let metadata = record(scope, doc).or_else(|| null_record(scope))?;
    let content = key(scope, content_type)?;
    put(scope, metadata, "nativeContentType", content.into())?;
    if !collection_records::set(scope, doc, metadata.into()) {
        return None;
    }
    {
        let _owner = DomScope::for_object(scope, doc);
        with_tree_mut(|tree| {
            tree.set_html_document(content_type == "text/html");
            tree.set_null_fragment_scripts(
                content_type != "text/html" && content_type != "application/xhtml+xml",
            )
        })
        .expect("metadata belongs to a native document");
    }
    let global = scope.get_current_context().global(scope);
    let namespace = crate_surface::engine_namespace_of(scope, global)?;
    let location_key = key(scope, "installInertDocumentLocation")?;
    let descriptor = namespace.get_own_property_descriptor(scope, location_key.into())?;
    let descriptor = v8::Local::<v8::Object>::try_from(descriptor).ok()?;
    let location_factory = field(scope, descriptor, "value")?;
    let location_factory = v8::Local::<v8::Function>::try_from(location_factory).ok()?;
    let undefined = v8::undefined(scope);
    location_factory.call(scope, undefined.into(), &[doc.into()])?;
    let private = initializer_key(scope)?;
    if let Some(function) = global
        .get_private(scope, private)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    {
        let url = key(scope, "about:blank")?;
        let undefined = v8::undefined(scope);
        function.call(
            scope,
            undefined.into(),
            &[doc.into(), url.into(), content.into()],
        )?;
    }
    Some(())
}
fn realm_prototype<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    which: u32,
) -> Option<v8::Local<'s, v8::Object>> {
    let context = scope.get_current_context();
    let factory = context.get_slot::<RealmPrototypes>()?.0.to_local(scope)?;
    let receiver = v8::undefined(scope);
    let which = v8::Integer::new_from_unsigned(scope, which);
    v8::Local::<v8::Object>::try_from(factory.call(scope, receiver.into(), &[which.into()])?).ok()
}

fn invoke<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
) -> Option<v8::Local<'s, v8::Value>> {
    let operation = args.get(0).to_rust_string_lossy(scope);
    let receiver = v8::Local::<v8::Object>::try_from(args.get(1)).ok()?;
    match operation.as_str() {
        "register" => {
            let callback = v8::Local::<v8::Function>::try_from(args.get(2)).ok()?;
            context_rehydrate::capture::<RealmPrototypes>(scope, callback)?;
            return Some(v8::undefined(scope).into());
        }
        "clonePrototype" => {
            let _dom = DomScope::for_object(scope, receiver);
            let handle = handle_of(scope, receiver)?;
            if with_tree(|tree| tree.node_type_id(handle)) != Some(9) || !args.get(2).is_object() {
                return None;
            }
            seed_clone_prototype(scope, receiver, args.get(2))?;
            return Some(v8::undefined(scope).into());
        }
        "implementation" => return invoke_implementation(scope, args, receiver),
        "baseURI" => {
            let _owner = DomScope::for_object(scope, receiver);
            handle_of(scope, receiver)?;
            return key(scope, &document_base::url()).map(Into::into);
        }
        "contentType" | "view" | "url" | "encoding" => {
            return invoke_document_prop(scope, receiver, &operation);
        }
        "qualifiedName" => return invoke_qualified_name(scope, receiver),
        _ => {}
    }
    let owner = document(scope, receiver)?;
    let context = owner.get_creation_context(scope)?;
    let id = dom_id_of(scope, owner);
    let registered = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .and_then(|entry| entry.to_local(scope))
            == Some(context)
    });
    if !registered {
        return None;
    }
    let _dom = DomScope::enter(id);
    let handle = handle_of(scope, owner)?;
    if with_tree(|tree| tree.node_type_id(handle)) != Some(9) {
        return None;
    }
    if operation == "standardQualifiedName" {
        let standard = with_tree(|tree| {
            tree.dom_conformance()
                .uses_standard(DomDecision::CreateDocumentQualifiedName)
        })?;
        return Some(v8::Boolean::new(scope, standard).into());
    }
    if operation == "check" {
        return Some(v8::undefined(scope).into());
    }
    let scope = &mut v8::ContextScope::new(scope, context);
    if operation == "doctype" {
        return invoke_doctype(scope, args, owner);
    }
    let prototype = if operation == "xml" {
        Some(realm_prototype(scope, 1)?)
    } else {
        None
    };
    let doc = parse_html_document(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
        false,
    );
    if operation == "html" {
        return invoke_html(scope, args, doc);
    }
    if operation != "xml" {
        return None;
    }
    let prototype = prototype?;
    let value = invoke_xml(scope, args, doc)?;
    if doc.set_prototype(scope, prototype.into()) != Some(true) {
        return None;
    }
    seed_clone_prototype(scope, doc, prototype.into())?;
    Some(value)
}

fn invoke_implementation<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    receiver: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    let _dom = DomScope::for_object(scope, receiver);
    let handle = handle_of(scope, receiver)?;
    if with_tree(|tree| tree.node_type_id(handle)) != Some(9) {
        return None;
    }
    let state = record(scope, receiver).or_else(|| null_record(scope))?;
    if let Some(implementation) = field(scope, state, "nativeImplementation") {
        return Some(implementation);
    }
    let context = receiver.get_creation_context(scope)?;
    let id = dom_id_of(scope, receiver);
    let registered = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .and_then(|entry| entry.to_local(scope))
            == Some(context)
    });
    if !registered {
        return None;
    }
    let scope = &mut v8::ContextScope::new(scope, context);
    let prototype = realm_prototype(scope, 0)?;
    let object = build_implementation_object(scope, receiver, state, prototype)?;
    Some(object.into())
}

/// Build the DOMImplementation wrapper for `receiver`, attach its native record to it and
/// cache it on the document's state.
fn build_implementation_object<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    receiver: v8::Local<'s, v8::Object>,
    state: v8::Local<'s, v8::Object>,
    prototype: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    let template = v8::ObjectTemplate::new(scope);
    template.set_internal_field_count(1);
    let object = template.new_instance(scope)?;
    if object.set_prototype(scope, prototype.into()) != Some(true) {
        return None;
    }
    let implementation_record = null_record(scope)?;
    let kind = key(scope, "DOMImplementation")?;
    put(scope, implementation_record, "kind", kind.into())?;
    put(scope, implementation_record, "document", receiver.into())?;
    if !collection_records::set(scope, object, implementation_record.into()) {
        return None;
    }
    put(scope, state, "nativeImplementation", object.into())?;
    if !collection_records::set(scope, receiver, state.into()) {
        return None;
    }
    Some(object)
}

fn invoke_document_prop<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    receiver: v8::Local<'s, v8::Object>,
    operation: &str,
) -> Option<v8::Local<'s, v8::Value>> {
    let _dom = DomScope::for_object(scope, receiver);
    let handle = handle_of(scope, receiver)?;
    if with_tree(|tree| tree.node_type_id(handle)) != Some(9) {
        return None;
    }
    match operation {
        "contentType" => record(scope, receiver)
            .and_then(|record| field(scope, record, "nativeContentType"))
            .or_else(|| key(scope, "text/html").map(Into::into)),
        "encoding" => record(scope, receiver)
            .and_then(|record| field(scope, record, "nativeEncoding"))
            .or_else(|| key(scope, "UTF-8").map(Into::into)),
        "url" => record(scope, receiver)
            .and_then(|record| field(scope, record, "nativeUrl"))
            .or_else(|| key(scope, &event_handlers::document_url()).map(Into::into)),
        _ => {
            let active = DOM.with(|state| {
                state
                    .borrow()
                    .as_ref()
                    .is_some_and(|state| state.browsing_context)
            });
            if !active || !frame_identity::document_live(DOM_ID.with(std::cell::Cell::get)) {
                return Some(v8::null(scope).into());
            }
            let context = receiver.get_creation_context(scope)?;
            Some(context.global(scope).into())
        }
    }
}

/// Internal metadata for a genuine document clone; never consult guest getters.
pub(super) fn clone_metadata<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
) -> Option<(String, String)> {
    let content = invoke_document_prop(scope, document, "contentType")?.to_rust_string_lossy(scope);
    let url = invoke_document_prop(scope, document, "url")?.to_rust_string_lossy(scope);
    Some((content, url))
}

fn invoke_qualified_name<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    receiver: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    let _dom = DomScope::for_object(scope, receiver);
    let handle = handle_of(scope, receiver)?;
    if with_tree(|tree| tree.node_type_id(handle)) != Some(1) {
        return Some(v8::undefined(scope).into());
    }
    let root = with_tree(Tree::root)?;
    let doc = wrap(scope, root);
    let Some(state) = record(scope, doc) else {
        return Some(v8::undefined(scope).into());
    };
    let Some(content) = field(scope, state, "nativeContentType") else {
        return Some(v8::undefined(scope).into());
    };
    if content.to_rust_string_lossy(scope) == "text/html" {
        return Some(v8::undefined(scope).into());
    }
    let name = with_tree(|tree| tree.qualified_name_utf16(handle)).flatten()?;
    Some(unit_string(scope, &name).into())
}

fn invoke_doctype<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    owner: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    let name = dom_units(scope, args.get(2))?;
    let public = dom_units(scope, args.get(3))?;
    let system = dom_units(scope, args.get(4))?;
    let _dom = DomScope::for_object(scope, owner);
    let node = with_tree_new_node(|tree| tree.create_document_type_units(&name, &public, &system))?;
    Some(wrap(scope, node).into())
}

fn invoke_html<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    doc: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    if args.get(2).boolean_value(scope) {
        let title = dom_units(scope, args.get(3))?;
        let _dom = DomScope::for_object(scope, doc);
        with_tree_mut(|tree| {
            let head = tree.query_selector("head")?;
            let element = tree.create_element("title");
            let text = tree.create_text_node_utf16(&title);
            tree.append_child(element, text);
            tree.append_child(head, element);
            Some(())
        })
        .flatten()?;
    }
    initialize(scope, doc, "text/html")?;
    Some(doc.into())
}

fn attach_xml_doctype<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    doc: v8::Local<'s, v8::Object>,
) -> Option<()> {
    let doctype = args.get(4).to_object(scope)?;
    {
        let _dom = DomScope::for_object(scope, doctype);
        let handle = handle_of(scope, doctype)?;
        if with_tree(|tree| tree.node_type_id(handle)) != Some(10) {
            return None;
        }
    }
    let node = document_basics::adopt(scope, doc, doctype).ok()?;
    let _dom = DomScope::for_object(scope, doc);
    let handle = handle_of(scope, node)?;
    with_tree_mut(|tree| tree.append_child(tree.root(), handle))
}

fn invoke_xml<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    doc: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    let namespace = if args.get(2).is_null() {
        None
    } else {
        Some(dom_units(scope, args.get(2))?)
    };
    let qualified = dom_units(scope, args.get(3))?;
    {
        let _dom = DomScope::for_object(scope, doc);
        with_tree_mut(|tree| {
            let root = tree.root();
            for child in tree.children(root) {
                tree.remove_child(root, child);
            }
        })?;
    }
    if !args.get(4).is_null_or_undefined() {
        attach_xml_doctype(scope, args, doc)?;
    }
    if !qualified.is_empty() {
        let _dom = DomScope::for_object(scope, doc);
        with_tree_mut(|tree| {
            let root = tree.root();
            let node = tree.create_element_namespace_units(namespace.as_deref(), &qualified);
            tree.append_child(root, node);
        })?;
    }
    let content = match namespace
        .as_deref()
        .map(String::from_utf16_lossy)
        .as_deref()
    {
        Some("http://www.w3.org/1999/xhtml") => "application/xhtml+xml",
        Some("http://www.w3.org/2000/svg") => "image/svg+xml",
        _ => "application/xml",
    };
    initialize(scope, doc, content)?;
    Some(doc.into())
}
fn dispatch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    if let Some(value) = invoke(scope, &args) {
        rv.set(value);
        return;
    }
    if scope.is_execution_terminating() {
        return;
    }
    if let Some(message) = key(scope, "Illegal invocation") {
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
    }
}
pub(crate) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__domImplementationNative", dispatch);
    run_js(scope, include_str!("dom_implementation.js"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_realm_prototype_fails_before_document_creation() {
        super::super::tests::init_v8();
        let isolate = &mut super::super::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
        let code = v8::String::new(scope, "globalThis.impl=document.implementation").unwrap();
        v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let owner = context.remove_slot::<RealmPrototypes>().unwrap();
        let before = NEXT_DOM_ID.with(std::cell::Cell::get);
        let code = v8::String::new(
            scope,
            "(()=>{try{impl.createDocument(null,'root')}catch(e){return e.name}})()",
        )
        .unwrap();
        let result = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(result.to_rust_string_lossy(scope), "TypeError");
        assert_eq!(NEXT_DOM_ID.with(std::cell::Cell::get), before);
        context.set_slot(owner);
        let code = v8::String::new(
            scope,
            "document.implementation.createDocument(null,'root').documentElement.localName",
        )
        .unwrap();
        let result = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(result.to_rust_string_lossy(scope), "root");
        reset();
    }
}
