//! Incremental HTML fragments. V8 owns the token and its parser-node pins.
use super::*;
use std::rc::Rc;
use turbo_dom_parser::rtdom::tree::{DocumentStream, FragmentFilter};

struct Parser {
    stream: DocumentStream,
    owner: u64,
    context: Handle,
    target: Handle,
}
struct Entry {
    token: v8::Weak<v8::Object>,
    parser: Rc<RefCell<Option<Parser>>>,
}
#[derive(Default)]
struct Registry(RefCell<Vec<Entry>>);
fn pins_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Private> {
    let name = v8::String::new(scope, "turbo.fragment-stream.pins").unwrap();
    v8::Private::for_api(scope, Some(name))
}
fn unpin(scope: &mut v8::PinScope, token: v8::Local<v8::Object>) {
    let key = pins_key(scope);
    let empty = v8::undefined(scope);
    token.set_private(scope, key, empty.into());
}
fn registry(scope: &mut v8::PinScope) -> Rc<Registry> {
    if let Some(registry) = scope.get_slot::<Rc<Registry>>() {
        return registry.clone();
    }
    let registry = Rc::new(Registry::default());
    scope.set_slot(registry.clone());
    registry
}
fn pin<'s>(scope: &mut v8::PinScope<'s, '_>, token: v8::Local<'s, v8::Object>, parser: &Parser) {
    let mut roots = parser.stream.roots();
    roots.push(parser.context);
    let wrappers: Vec<v8::Local<v8::Value>> = roots
        .into_iter()
        .map(|root| wrap(scope, root).into())
        .collect();
    let array = v8::Array::new_with_elements(scope, &wrappers);
    let key = pins_key(scope);
    token.set_private(scope, key, array.into());
}
fn create<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
) -> v8::Local<'s, v8::Object> {
    // Only the captured JS sink calls this helper, after native DOM brand checks.
    let context = v8::Local::<v8::Object>::try_from(args.get(1)).expect("scratch Element");
    let target = v8::Local::<v8::Object>::try_from(args.get(2)).expect("insertion target");
    let _owner = DomScope::for_object(scope, target);
    let context = handle_of(scope, context).expect("native scratch Element");
    let target = handle_of(scope, target).expect("native insertion target");
    let before = v8::Local::<v8::Object>::try_from(args.get(3))
        .ok()
        .and_then(|node| handle_of(scope, node));
    let config = v8::Local::<v8::Object>::try_from(args.get(4))
        .ok()
        .and_then(|record| sanitizer::Config::read(scope, record));
    let safe = args.get(5).is_true();
    let filter: Option<FragmentFilter> = config.map(|config| {
        Rc::new(move |tree: &mut Tree, node| config.stream_node(tree, node, safe)) as FragmentFilter
    });
    let stream =
        with_tree_mut(|tree| DocumentStream::new_fragment(tree, context, target, before, filter))
            .expect("installed document");
    let stream = stream.expect("the private caller supplies a freshly created Element context");
    let parser = Rc::new(RefCell::new(Some(Parser {
        stream,
        owner: DOM_ID.with(|id| id.get()),
        context,
        target,
    })));
    let token = v8::Object::new(scope);
    pin(scope, token, parser.borrow().as_ref().unwrap());
    let finalized = parser.clone();
    let token_weak = v8::Weak::with_guaranteed_finalizer(
        scope,
        token,
        Box::new(move || {
            finalized.borrow_mut().take();
        }),
    );
    let registry = registry(scope);
    let mut entries = registry.0.borrow_mut();
    entries.retain(|entry| !entry.token.is_empty());
    entries.push(Entry {
        token: token_weak,
        parser,
    });
    token
}
pub(super) fn native<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let operation = args.get(0).to_rust_string_lossy(scope);
    if operation == "open" {
        rv.set(create(scope, &args).into());
        return;
    }
    let token = v8::Local::<v8::Object>::try_from(args.get(1)).expect("private stream token");
    let registry = registry(scope);
    let parser = registry
        .0
        .borrow()
        .iter()
        .find(|entry| {
            entry
                .token
                .to_local(scope)
                .is_some_and(|value| value.strict_equals(token.into()))
        })
        .map(|entry| entry.parser.clone());
    let parser = parser.expect("private registered stream token");
    if operation == "abort" {
        parser.borrow_mut().take();
        unpin(scope, token);
        return;
    }
    let mut borrowed = parser.borrow_mut();
    let state = borrowed
        .as_mut()
        .expect("WritableStream invokes only active sinks");
    let _owner = DomScope::enter(state.owner);
    let units = if operation == "write" {
        let value = v8::Local::<v8::String>::try_from(args.get(2)).expect("converted chunk");
        string_code_units(scope, value)
    } else {
        Vec::new()
    };
    range_live::prepare_parser(scope);
    let result = with_tree_mut(|tree| {
        if operation == "write" {
            state.stream.write(tree, &units)
        } else {
            state.stream.close(tree)
        }
    })
    .unwrap_or(Err("fragment stream owner unavailable"));
    if let Err(message) = result {
        drop(borrowed);
        parser.borrow_mut().take();
        unpin(scope, token);
        throw_dom_error(scope, "InvalidStateError", message);
        return;
    }
    range_live::refresh_parser_records(scope);
    pin(scope, token, state);
    let target = state.target;
    let inserted = state.stream.take_inserted();
    drop(borrowed);
    if operation != "write" {
        parser.borrow_mut().take();
    }
    let inserted = with_tree(|tree| {
        inserted
            .into_iter()
            .filter(|&node| {
                let mut current = Some(node);
                while let Some(node) = current {
                    if node == target {
                        return true;
                    }
                    current = tree.parent(node);
                }
                false
            })
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    let target_object = wrap(scope, target);
    let nodes: Vec<_> = inserted.iter().map(|&node| wrap(scope, node)).collect();
    for &node in &inserted {
        script_state::parsed(node, true);
    }
    form_checked_state::parsed(target);
    custom_elements::parser_inserted(scope, target_object, &nodes, None);
    // bind_method's ownership callback flushes observers, media and CE reactions.
    if operation != "write" {
        parser.borrow_mut().take();
        unpin(scope, token);
    }
}
