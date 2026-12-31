//! Private phased Window dispatch and listener option capabilities.
use super::*;

/// Nonthrowing host check for Window unload listener registration.
/// Return false only when this document's policy denies unload.
pub type WindowUnloadAllowed = for<'s, 'i> fn(&mut v8::PinScope<'s, 'i>) -> bool;
struct UnloadAllowed(WindowUnloadAllowed);
struct PerformanceClock {
    start: std::time::Instant,
    origin: f64,
}

/// Set the trusted registration policy for this Window; absent permits unload.
pub fn set_window_unload_allowed(
    context: v8::Local<v8::Context>,
    allowed: Option<WindowUnloadAllowed>,
) {
    if let Some(allowed) = allowed {
        context.set_slot(std::rc::Rc::new(UnloadAllowed(allowed)));
    } else {
        context.remove_slot::<UnloadAllowed>();
    }
}

pub(super) fn unload_allowed(scope: &mut v8::PinScope, context: v8::Local<v8::Context>) -> bool {
    let allowed = context.get_slot::<UnloadAllowed>().map(|slot| slot.0);
    let Some(check) = allowed else {
        return true;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    check(scope)
}

pub(crate) struct WindowPhases(v8::Weak<v8::Function>);
struct ListenerParser(v8::Weak<v8::Function>);
struct SignalReader(v8::Weak<v8::Function>);
struct WindowInterfaces(v8::Weak<v8::Function>);
struct SignalSubscription(v8::Weak<v8::Function>);
struct ErrorGetters(Vec<v8::Weak<v8::Function>>);
fn_slots!(
    [
        WindowPhases,
        ListenerParser,
        SignalReader,
        WindowInterfaces,
        SignalSubscription,
    ],
    context_rehydrate::Entry {
        name: concat!(module_path!(), "::ErrorGetters"),
        set: |scope, context, value| {
            let Some(getters) = context_rehydrate::functions_of(scope, value) else {
                return false;
            };
            context.set_slot(std::rc::Rc::new(ErrorGetters(getters)));
            true
        },
        get: |scope, context| {
            let Some(getters) = context.get_slot::<ErrorGetters>() else {
                return Vec::new();
            };
            context_rehydrate::locals(scope, &getters.0.iter().collect::<Vec<_>>())
        },
    },
);
fn records(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let operation = args.get(0).to_rust_string_lossy(scope);
    if operation == "performanceNow" || operation == "performanceTimeOrigin" {
        let context = scope.get_current_context();
        if context.get_slot::<PerformanceClock>().is_none() {
            let origin = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0.0, |time| time.as_secs_f64() * 1000.0);
            context.set_slot(std::rc::Rc::new(PerformanceClock {
                start: std::time::Instant::now(),
                origin,
            }));
        }
        let clock = context.get_slot::<PerformanceClock>().unwrap();
        let value = if operation == "performanceTimeOrigin" {
            clock.origin
        } else {
            clock.start.elapsed().as_secs_f64() * 1000.0
        };
        rv.set(v8::Number::new(scope, value).into());
        return;
    }
    if operation == "windowUnloadAllowed" {
        let Some(context) = v8::Local::<v8::Object>::try_from(args.get(1))
            .ok()
            .and_then(|target| target.get_creation_context(scope))
        else {
            return;
        };
        let value = unload_allowed(scope, context);
        rv.set(v8::Boolean::new(scope, value).into());
        return;
    }
    // turbo-dom#382: drain microtasks before the next listener runs in a non-Node EventTarget
    // dispatch (IDB transaction deactivation observable). Takes no object argument.
    if operation == "microtaskCheckpoint" {
        scope.perform_microtask_checkpoint();
        return;
    }
    let Ok(object) = v8::Local::<v8::Object>::try_from(args.get(1)) else {
        return;
    };
    if operation == "windowEventBrand" {
        let valid = object.get_creation_context(scope).is_some_and(|context| {
            context.get_slot::<WindowPhases>().is_some()
                && context.global(scope).strict_equals(object.into())
        });
        rv.set(v8::Boolean::new(scope, valid).into());
        return;
    }
    if operation == "windowPerformance" || operation == "windowPerformanceSet" {
        let write = operation == "windowPerformanceSet";
        let valid = object.get_creation_context(scope).is_some_and(|context| {
            (write || context.get_slot::<WindowPhases>().is_some())
                && context.global(scope).strict_equals(object.into())
        });
        if valid {
            let name = v8::String::new(scope, "turbo-dom.Window.performance").unwrap();
            let key = v8::Private::for_api(scope, Some(name));
            if write {
                object.set_private(scope, key, args.get(2));
            } else if let Some(value) = object.get_private(scope, key) {
                rv.set(value);
            }
        }
        return;
    }
    if operation == "windowEvent" {
        if let Some(context) = object.get_creation_context(scope) {
            if let Some(state) = context.get_slot::<CurrentEvent>() {
                if let Some(value) = state.0.borrow().last() {
                    rv.set(v8::Local::new(scope, value).into());
                }
            }
        }
        return;
    }
    if operation == "targetChanged" {
        event_brands::notify_native_event_target(scope, object);
        return;
    }
    if operation == "subscription" {
        let Ok(hook) = v8::Local::<v8::Function>::try_from(args.get(2)) else {
            return;
        };
        let signal = v8::Weak::new(scope, object);
        let hook = v8::Weak::new(scope, hook);
        subscription(scope, &signal, &hook, args.get(3).is_true());
        return;
    }
    if operation == "aborted" {
        aborted_operation(scope, object, &mut rv);
        return;
    }
    if operation == "error" {
        error_operation(scope, object, &mut rv);
        return;
    }
    if operation == "call" {
        call_operation(scope, &args, object, &mut rv);
        return;
    }
    if operation == "event" {
        if let Some(record) = event_record(scope, object) {
            rv.set(record.into());
        }
        return;
    }
    abort_slot_operation(scope, &operation, &args, object, &mut rv);
}

/// Get/set the per-object private slot for the Abort family (target / signal / controller).
fn abort_slot_operation(
    scope: &mut v8::PinScope,
    operation: &str,
    args: &v8::FunctionCallbackArguments,
    object: v8::Local<v8::Object>,
    rv: &mut v8::ReturnValue,
) {
    let family = if operation.starts_with("target") {
        "target"
    } else if operation.starts_with("signal") {
        "signal"
    } else {
        "controller"
    };
    let name = v8::String::new(scope, &format!("turbo-dom.Abort.{family}")).unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if operation.ends_with("Set") {
        object.set_private(scope, key, args.get(2));
    }
    if let Some(value) = object.get_private(scope, key) {
        rv.set(value);
    }
}
/// `native('aborted', signal)`: run the signal-reader attached to the
/// current context on `signal` and return its result.
fn aborted_operation(
    scope: &mut v8::PinScope,
    object: v8::Local<v8::Object>,
    rv: &mut v8::ReturnValue,
) {
    let Some(context) = object.get_creation_context(scope) else {
        return;
    };
    let Some(reader) = context.get_slot::<SignalReader>() else {
        return;
    };
    let reader = dom_ownership::local(scope, &reader.0);
    let receiver = v8::undefined(scope).into();
    if let Some(value) = reader.call(scope, receiver, &[object.into()]) {
        rv.set(value);
    }
}

/// `native('error', error)`: read the error's five legacy getters (name,
/// message, filename, lineno, colno, in that order) and return an Array of
/// their values.
fn error_operation(
    scope: &mut v8::PinScope,
    object: v8::Local<v8::Object>,
    rv: &mut v8::ReturnValue,
) {
    let Some(context) = object.get_creation_context(scope) else {
        return;
    };
    let Some(getters) = context.get_slot::<ErrorGetters>() else {
        return;
    };
    if getters.0.len() != 5 {
        return;
    }
    let scope = std::pin::pin!(v8::TryCatch::new(scope));
    let scope = &mut scope.init();
    let mut values = Vec::with_capacity(5);
    for getter in &getters.0 {
        let getter = dom_ownership::local(scope, getter);
        let Some(value) = getter.call(scope, object.into(), &[]) else {
            return;
        };
        values.push(value);
    }
    rv.set(v8::Array::new_with_elements(scope, &values).into());
}

/// `native('call', event, callback, receiver, handlerArguments?)`: run one listener of
/// `event` from the script dispatch paths and return what it returned.
fn call_operation<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments,
    event: v8::Local<v8::Object>,
    rv: &mut v8::ReturnValue,
) {
    let mut values = vec![event.into()];
    if let Ok(list) = v8::Local::<v8::Array>::try_from(args.get(4)) {
        values = (0..list.length())
            .filter_map(|index| list.get_index(scope, index))
            .collect();
    }
    if let Called::Returned(value) =
        call_listener(scope, event, args.get(2), args.get(3), &values, true)
    {
        rv.set(value);
    }
}

/// How one listener call ended ([`call_listener`]).
pub(super) enum Called<'s> {
    /// The callback returned this value.
    Returned(v8::Local<'s, v8::Value>),
    /// The callback threw (the exception was reported) or was not called.
    Threw,
    /// Execution is terminating: the termination was handed back to the caller.
    Terminated,
}

#[derive(Default)]
struct CurrentEvent(std::cell::RefCell<Vec<v8::Global<v8::Object>>>);
struct CurrentEventGuard(std::rc::Rc<CurrentEvent>);
impl Drop for CurrentEventGuard {
    fn drop(&mut self) {
        self.0 .0.borrow_mut().pop();
    }
}

/// DOM "inner invoke" for one listener of `event`: call `callback` (a function, with
/// `receiver` as `this`, or an object's `handleEvent`, with the object as `this`). An
/// exception it throws is reported at the callback's window (located like Chrome 156), and the
/// event's did-listeners-throw flag is set (turbo-dom#301). Chrome mode skips a
/// non-callable `handleEvent`; spec mode reports a TypeError in its callback realm.
///
/// turbo-dom#382: a microtask checkpoint runs after every listener invocation, so a
/// microtask queued inside listener A (IDB transaction deactivation, Promise.resolve().then,
/// resolved-Promise microtasks) has settled by the time listener B is invoked — like
/// Chrome 156's "clean up after running a callback" step.
pub(super) fn call_listener<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    event: v8::Local<v8::Object>,
    callback: v8::Local<v8::Value>,
    receiver: v8::Local<v8::Value>,
    args: &[v8::Local<v8::Value>],
    expose_window_event: bool,
) -> Called<'s> {
    let Ok(object) = v8::Local::<v8::Object>::try_from(callback) else {
        return Called::Threw;
    };
    let context = object
        .get_creation_context(scope)
        .unwrap_or_else(|| scope.get_current_context());
    let _current_event = if expose_window_event {
        let state = context.get_slot::<CurrentEvent>().unwrap_or_else(|| {
            let state = std::rc::Rc::new(CurrentEvent::default());
            context.set_slot(state.clone());
            state
        });
        state.0.borrow_mut().push(v8::Global::new(scope, event));
        Some(CurrentEventGuard(state))
    } else {
        None
    };
    let (result, caught) = {
        v8::tc_scope!(let scope, scope);
        let result = if let Ok(function) = v8::Local::<v8::Function>::try_from(callback) {
            function.call(scope, receiver, args)
        } else {
            match get_prop(scope, object, "handleEvent") {
                Some(value) => match v8::Local::<v8::Function>::try_from(value) {
                    Ok(function) => function.call(scope, callback, args),
                    Err(_) => {
                        // DOM-DEVIATION:event-listener-noncallable-operation: Chrome skips a non-callable operation.
                        if dom_conformance(scope)
                            .uses_standard(DomDecision::EventListenerNoncallableOperation)
                        {
                            let parent: &mut v8::PinScope<'_, '_> = scope;
                            let scope = &mut v8::ContextScope::new(parent, context);
                            let text =
                                v8::String::new(scope, "EventListener.handleEvent is not callable")
                                    .unwrap();
                            let exception = v8::Exception::type_error(scope, text);
                            scope.throw_exception(exception);
                        }
                        None
                    }
                },
                None => None,
            }
        };
        // A terminated listener ends the dispatch: hand the caught termination
        // back. A native FunctionCallback that called TerminateExecution without
        // running any further JS inside the call leaves the terminate request
        // un-propagated — has_terminated() / is_execution_terminating() stay
        // false until some JS actually runs and the interrupt handler surfaces
        // the termination (turbo-dom#680). Force that surfacing now so a
        // watchdog listener that terminates stops the dispatch deterministically,
        // matching the behaviour when a JS listener calls __terminate().
        if !scope.has_terminated() && !scope.is_execution_terminating() {
            let empty = v8::String::empty(scope);
            v8::Script::compile(scope, empty, None).and_then(|script| script.run(scope));
        }
        if scope.has_terminated() {
            scope.rethrow();
            return Called::Terminated;
        }
        if scope.is_execution_terminating() {
            return Called::Terminated;
        }
        // Like Chrome 156, a thrown Error is located where it was created, any other value
        // where it was thrown.
        let caught = scope.exception().map(|exception| {
            let message = match scope.message() {
                Some(message) if !exception.is_native_error() => message,
                _ => v8::Exception::create_message(scope, exception),
            };
            (exception, message)
        });
        (result, caught)
    };
    drop(_current_event);
    let Some((exception, message)) = caught else {
        return result.map_or(Called::Threw, Called::Returned);
    };
    let text = uncaught_text(scope, exception, message);
    if let Some(record) = event_record(scope, event) {
        let yes = v8::Boolean::new(scope, true);
        set_prop(scope, record, "threw", yes.into());
    }
    let context = object
        .get_creation_context(scope)
        .unwrap_or_else(|| scope.get_current_context());
    let scope = &mut v8::ContextScope::new(scope, context);
    custom_elements::report_message(scope, exception, text, message);
    Called::Threw
}

/// The reported message of a thrown value, like Chrome 156: V8's ("Uncaught Error: boom",
/// "Uncaught 42") for an Error or a primitive; for any other object `"Uncaught " +
/// String(value)`, or "Uncaught exception" when that conversion throws.
fn uncaught_text<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    exception: v8::Local<v8::Value>,
    message: v8::Local<v8::Message>,
) -> v8::Local<'s, v8::String> {
    if !exception.is_object() || exception.is_native_error() {
        return message.get(scope);
    }
    let converted = {
        v8::tc_scope!(let scope, scope);
        exception.to_string(scope)
    };
    let prefix = v8::String::new(scope, "Uncaught ").unwrap();
    converted
        .and_then(|text| v8::String::concat(scope, prefix, text))
        .unwrap_or_else(|| v8::String::new(scope, "Uncaught exception").unwrap())
}

/// Window `reportError(e)`: report `e` like an uncaught exception (HTML).
fn report_error(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    if args.length() == 0 {
        let message = v8::String::new(
            scope,
            "Failed to execute 'reportError' on 'Window': 1 argument required, but only 0 present.",
        )
        .unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return;
    }
    custom_elements::report_value(scope, args.get(0));
}

pub(super) fn install(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__windowListenerNative", records);
    let template = v8::FunctionTemplate::builder(ext!(FunctionCallback, report_error))
        .constructor_behavior(v8::ConstructorBehavior::Throw)
        .length(1)
        .build(scope);
    template.remove_prototype();
    // Same engine-template invariant as bind_method; no guest code runs here.
    let function = template.get_function(scope).unwrap();
    let name = v8::String::new(scope, "reportError").unwrap();
    function.set_name(name);
    global.set(scope, name.into(), function.into());
    run_js(scope, include_str!("event_listeners.js"));
    // turbo-dom#488: the AbortSignal.timeout / .any polyfill runs as its own
    // `run_js` call so that a throw inside the main IIFE cannot silently prevent
    // the override from installing. The polyfill captures its dependencies from
    // globalThis / AbortSignal.prototype independently.
    run_js(scope, include_str!("abort_signal_polyfill.js"));
    for (name, family) in [
        ("__captureWindowEventPhase", 0),
        ("__captureListenerOptions", 1),
        ("__captureSignalAborted", 2),
        ("__captureWindowEventInterfaces", 3),
        ("__captureSignalSubscription", 4),
    ] {
        // invariant: engine-built name, far below V8's string length limit
        let key = v8::String::new(scope, name).unwrap();
        if let Some(function) = global
            .get(scope, key.into())
            .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
        {
            let captured = match family {
                0 => context_rehydrate::capture::<WindowPhases>(scope, function),
                1 => context_rehydrate::capture::<ListenerParser>(scope, function),
                2 => context_rehydrate::capture::<SignalReader>(scope, function),
                3 => context_rehydrate::capture::<WindowInterfaces>(scope, function),
                _ => context_rehydrate::capture::<SignalSubscription>(scope, function),
            };
            if captured.is_none() {
                return;
            }
        }
        global.delete(scope, key.into());
    }
    capture_window_event_interfaces(scope);
}
fn owner<'s>(scope: &mut v8::PinScope<'s, '_>) -> Option<v8::Local<'s, v8::Context>> {
    let owner = DOM_CONTEXTS
        .with(|contexts| contexts.borrow().get(&DOM_ID.with(|id| id.get())).cloned())?;
    Some(dom_ownership::local(scope, &owner))
}
pub(super) fn window<'s>(scope: &mut v8::PinScope<'s, '_>) -> Option<v8::Local<'s, v8::Object>> {
    if !DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .is_some_and(|dom| dom.browsing_context)
    }) {
        return None;
    }
    Some(owner(scope)?.global(scope))
}
pub(super) fn phase(scope: &mut v8::PinScope, event: v8::Local<v8::Object>, capture: bool) {
    let Some(context) = owner(scope) else {
        return;
    };
    let Some(dispatcher) = context.get_slot::<WindowPhases>() else {
        return;
    };
    let function = dom_ownership::local(scope, &dispatcher.0);
    let flag = v8::Boolean::new(scope, capture);
    let receiver = v8::undefined(scope).into();
    function.call(scope, receiver, &[event.into(), flag.into()]);
}
pub(super) fn options<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments,
    remove: bool,
    passive: bool,
) -> Option<v8::Local<'s, v8::Object>> {
    let context = scope.get_current_context();
    let parser = context.get_slot::<ListenerParser>()?;
    let function = dom_ownership::local(scope, &parser.0);
    let remove = v8::Boolean::new(scope, remove);
    let passive = v8::Boolean::new(scope, passive);
    let receiver = v8::undefined(scope).into();
    function
        .call(
            scope,
            receiver,
            &[
                args.get(0),
                args.get(1),
                args.get(2),
                remove.into(),
                passive.into(),
            ],
        )?
        .to_object(scope)
}
pub(super) fn aborted(scope: &mut v8::PinScope, signal: &v8::Weak<v8::Object>) -> bool {
    let Some(signal) = signal.to_local(scope) else {
        return true;
    };
    let context = signal
        .get_creation_context(scope)
        .unwrap_or_else(|| scope.get_current_context());
    let Some(reader) = context.get_slot::<SignalReader>() else {
        return true;
    };
    let function = dom_ownership::local(scope, &reader.0);
    let receiver = v8::undefined(scope).into();
    function
        .call(scope, receiver, &[signal.into()])
        .is_none_or(|value| value.is_true())
}

/// Capture trusted post-bootstrap interface getters without exposing a page setter.
pub fn capture_window_event_interfaces(scope: &mut v8::PinScope) {
    let owner = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .map_or(0, |id| id.0);
    let _owner = DomScope::enter(owner);
    range_contents::capture_interfaces(scope);
    let context = scope.get_current_context();
    let Some(updater) = context.get_slot::<WindowInterfaces>() else {
        return;
    };
    let function = dom_ownership::local(scope, &updater.0);
    let global = context.global(scope);
    let values = v8::Object::new(scope);
    let key = v8::String::new(scope, "DOMException").unwrap();
    if let Some(exception) = global
        .get(scope, key.into())
        .filter(|value| value.is_function())
    {
        // The host's installed DOMException becomes the realm's interface: every binding
        // module resolves its exceptions through the registration (turbo-surf#42).
        if let Ok(constructor) = v8::Local::<v8::Function>::try_from(exception) {
            register_dom_exception(scope, constructor);
        }
        set_prop(scope, values, "DOMException", exception);
    }
    for (interface, names) in [
        (
            "AbortSignal",
            &["aborted", "addEventListener", "removeEventListener"][..],
        ),
        (
            "ErrorEvent",
            &["message", "filename", "lineno", "colno", "error"][..],
        ),
    ] {
        // invariant: engine-built name, far below V8's string length limit
        let key = v8::String::new(scope, interface).unwrap();
        let Some(constructor) = global
            .get(scope, key.into())
            .and_then(|value| value.to_object(scope))
        else {
            continue;
        };
        let key = v8::String::new(scope, "prototype").unwrap();
        let Some(prototype) = constructor
            .get(scope, key.into())
            .and_then(|value| value.to_object(scope))
        else {
            continue;
        };
        let mut functions = Vec::with_capacity(names.len());
        let mut getters = Vec::new();
        let mut getter_values = Vec::new();
        for (index, name) in names.iter().enumerate() {
            // invariant: engine-built name, far below V8's string length limit
            let key = v8::String::new(scope, name).unwrap();
            let value = if interface == "AbortSignal" && index > 0 {
                prototype.get(scope, key.into())
            } else {
                prototype
                    .get_own_property_descriptor(scope, key.into())
                    .and_then(|value| value.to_object(scope))
                    .and_then(|descriptor| {
                        let key = v8::String::new(scope, "get").unwrap();
                        descriptor.get(scope, key.into())
                    })
            };
            if let Some(value) = value.filter(|value| value.is_function()) {
                functions.push(value);
                if interface == "ErrorEvent" {
                    // invariant: value produced by engine code, never page input
                    let function = v8::Local::<v8::Function>::try_from(value).unwrap();
                    getter_values.push(value);
                    let Some(function) = dom_ownership::helper_function(scope, function) else {
                        return;
                    };
                    getters.push(function);
                }
            } else {
                functions.push(v8::undefined(scope).into());
            }
        }
        if interface == "ErrorEvent" {
            context.set_slot(std::rc::Rc::new(ErrorGetters(getters)));
            let stored = v8::Array::new_with_elements(scope, &getter_values);
            context_rehydrate::store(
                scope,
                concat!(module_path!(), "::ErrorGetters"),
                stored.into(),
            );
        }
        let functions = v8::Array::new_with_elements(scope, &functions);
        set_prop(scope, values, interface, functions.into());
    }
    let receiver = v8::undefined(scope).into();
    function.call(scope, receiver, &[values.into()]);
}

#[derive(Clone)]
pub(super) struct Listener {
    pub callback: v8::Weak<v8::Object>,
    pub id: u32,
    pub node: v8::Weak<v8::Object>,
    pub capture: bool,
    pub once: bool,
    pub passive: bool,
    pub signal: Option<v8::Weak<v8::Object>>,
    pub removed: std::rc::Rc<std::cell::Cell<bool>>,
    pub abort_hook: Option<v8::Weak<v8::Function>>,
    /// True only for the wrapper listener a GlobalEventHandlers `on*` IDL setter registers
    /// (`el.onclick = fn`, or a lazily compiled `onclick="…"` content attribute, both of which
    /// install through the same setter — turbo-dom#172). Default false for every genuine
    /// `addEventListener`. Purely additive: it never changes dispatch or removal, only how the
    /// host-internals listener accessor sources the entry (property vs attribute vs
    /// addEventListener).
    pub inline_handler: bool,
}
fn subscription(
    scope: &mut v8::PinScope,
    signal: &v8::Weak<v8::Object>,
    hook: &v8::Weak<v8::Function>,
    add: bool,
) {
    let Some(signal) = signal.to_local(scope) else {
        return;
    };
    let Some(context) = signal.get_creation_context(scope) else {
        return;
    };
    let Some(dispatcher) = context.get_slot::<SignalSubscription>() else {
        return;
    };
    let Some(function) = dispatcher.0.to_local(scope) else {
        return;
    };
    let Some(hook) = hook.to_local(scope) else {
        return;
    };
    let flag = v8::Boolean::new(scope, add);
    let receiver = v8::undefined(scope).into();
    function.call(scope, receiver, &[signal.into(), hook.into(), flag.into()]);
}
thread_local! {
    static NODE_SUBSCRIPTIONS: RefCell<HashMap<u32,v8::Weak<v8::Object>>> = RefCell::new(HashMap::new());
    static NEXT_LISTENER: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
}
#[derive(Default)]
pub(super) struct IsolationState {
    subscriptions: HashMap<u32, v8::Weak<v8::Object>>,
    next_listener: u32,
}
pub(super) fn isolation_available() -> bool {
    NODE_SUBSCRIPTIONS.try_with(|_| ()).is_ok()
}
pub(super) fn take_isolation_state() -> IsolationState {
    IsolationState {
        subscriptions: NODE_SUBSCRIPTIONS.with(|rows| std::mem::take(&mut *rows.borrow_mut())),
        next_listener: NEXT_LISTENER.with(|next| next.replace(1)),
    }
}
pub(super) fn put_isolation_state(state: IsolationState) {
    NODE_SUBSCRIPTIONS.with(|rows| *rows.borrow_mut() = state.subscriptions);
    NEXT_LISTENER.with(|next| next.set(state.next_listener.max(1)));
}
pub(super) fn reset_node_subscriptions() {
    let _ = NODE_SUBSCRIPTIONS.try_with(|state| state.borrow_mut().clear());
}
pub(super) fn own_listener<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
    callback: v8::Local<'s, v8::Object>,
    signal: Option<v8::Local<'s, v8::Object>>,
) -> Option<u32> {
    let id = NEXT_LISTENER.with(|counter| {
        let id = counter.get();
        counter.set(id.checked_add(1)?);
        Some(id)
    })?;
    let record = v8::Object::new(scope);
    let null = v8::null(scope);
    record.set_prototype(scope, null.into())?;
    let key = v8::String::new(scope, "callback")?;
    record.create_data_property(scope, key.into(), callback.into())?;
    if let Some(signal) = signal {
        let key = v8::String::new(scope, "signal")?;
        record.create_data_property(scope, key.into(), signal.into())?;
    }
    dom_ownership::retain_listener(scope, node, id, record)?;
    Some(id)
}
pub(super) fn detach(scope: &mut v8::PinScope, listener: &Listener) {
    NODE_SUBSCRIPTIONS.with(|state| {
        state.borrow_mut().remove(&listener.id);
    });
    if let Some(node) = listener.node.to_local(scope) {
        dom_ownership::release_listener(scope, node, listener.id);
    }
    if let (Some(signal), Some(hook)) = (&listener.signal, &listener.abort_hook) {
        subscription(scope, signal, hook, false);
    }
}
fn abort_listener(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let Some(id) = args.data().uint32_value(scope) else {
        return;
    };
    let node = NODE_SUBSCRIPTIONS.with(|state| {
        state
            .borrow()
            .get(&id)
            .and_then(|node| node.to_local(scope))
    });
    let Some(node) = node else {
        NODE_SUBSCRIPTIONS.with(|state| {
            state.borrow_mut().remove(&id);
        });
        return;
    };
    let _dom = DomScope::for_object(scope, node);
    let removed = LISTENERS.with(|state| {
        let mut state = state.borrow_mut();
        let mut removed = Vec::new();
        for list in state.values_mut() {
            list.retain(|listener| {
                if listener.id == id {
                    listener.removed.set(true);
                    removed.push(listener.clone());
                    false
                } else {
                    true
                }
            });
        }
        removed
    });
    for listener in removed {
        detach(scope, &listener);
    }
}
pub(super) fn attach(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    _kind: &str,
    listener: &mut Listener,
) {
    let Some(signal) = &listener.signal else {
        return;
    };
    let Some(signal_object) = signal.to_local(scope) else {
        return;
    };
    let Some(context) = signal_object.get_creation_context(scope) else {
        return;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let data = v8::Integer::new_from_unsigned(scope, listener.id);
    let Some(hook) = v8::Function::builder(ext!(FunctionCallback, abort_listener))
        .data(data.into())
        .build(scope)
    else {
        return;
    };
    NODE_SUBSCRIPTIONS.with(|state| {
        state
            .borrow_mut()
            .insert(listener.id, v8::Weak::new(scope, node));
    });
    let hook = v8::Weak::new(scope, hook);
    subscription(scope, signal, &hook, true);
    listener.abort_hook = Some(hook);
}

pub(super) fn clear_context(context: v8::Local<v8::Context>) {
    context.remove_slot::<WindowPhases>();
    context.remove_slot::<ListenerParser>();
    context.remove_slot::<SignalReader>();
    context.remove_slot::<WindowInterfaces>();
    context.remove_slot::<SignalSubscription>();
    context.remove_slot::<ErrorGetters>();
}
pub(super) fn sweep_collected_listeners(scope: &mut v8::PinScope) {
    fn remove_dead(
        listeners: &mut HashMap<(Handle, String), Vec<Listener>>,
        removed: &mut Vec<Listener>,
    ) {
        listeners.retain(|_, list| {
            list.retain(|listener| {
                if listener.node.is_empty() {
                    listener.removed.set(true);
                    removed.push(listener.clone());
                    false
                } else {
                    true
                }
            });
            !list.is_empty()
        });
    }
    let mut removed = Vec::new();
    LISTENERS.with(|state| remove_dead(&mut state.borrow_mut(), &mut removed));
    OTHER_DOMS.with(|states| {
        for state in states.borrow_mut().values_mut() {
            remove_dead(&mut state.listeners, &mut removed);
        }
    });
    for listener in removed {
        detach(scope, &listener);
    }
    NODE_SUBSCRIPTIONS.with(|state| state.borrow_mut().retain(|_, node| !node.is_empty()));
}
#[cfg(test)]
pub(super) fn subscription_count() -> usize {
    NODE_SUBSCRIPTIONS.with(|state| state.borrow().len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval_value<'s>(scope: &mut v8::PinScope<'s, '_>, src: &str) -> v8::Local<'s, v8::Value> {
        let source = v8::String::new(scope, src).unwrap();
        v8::Script::compile(scope, source, None)
            .and_then(|s| s.run(scope))
            .unwrap_or_else(|| panic!("eval failed: {src}"))
    }

    /// Kills surviving mutants at 547:5 (`isolation_available -> false` polarity only) /
    /// 550:5 / 556:5 / 560:5: the `take_isolation_state`, `put_isolation_state`, and
    /// `reset_node_subscriptions` helpers. Each helper is observed by the signal-
    /// subscription census it is meant to drive — taking the state drains
    /// `NODE_SUBSCRIPTIONS`, putting it back restores it, and `reset_node_subscriptions`
    /// empties it. A no-op or `Default::default()` body for any of them makes the census
    /// count diverge from the expectation on the matching line.
    ///
    /// Note (R2-fresh M2, 2026-11-09): the `isolation_available -> true` mutant is
    /// equivalent in this test because `isolation_available()` is already true in a
    /// bound-TLS test context, so the `assert!` below would pass either way. Killing the
    /// `-> true` polarity requires TLS-teardown scaffolding that the surrounding test
    /// harness does not provide; what this test kills is the `-> false` polarity (by
    /// observing a positive subscription count after a binding-installed listener runs)
    /// plus the take / put / reset helpers via the subscription_count observations
    /// below. The `assert!(isolation_available())` is kept as an informative precondition
    /// — it documents that the TLS is bound for the rest of the assertions — not as
    /// part of the 547:5 `-> true` kill chain.
    #[test]
    fn isolation_helpers_drain_restore_and_clear_signal_subscriptions() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        // In-process isolation is live during an installed native binding call: a `false`
        // replacement for the body would disable every isolation hop (dom_isolation's
        // `thread_available` reads this), and the whole setup below would never see a
        // positive subscription count.
        assert!(isolation_available());
        assert_eq!(subscription_count(), 0);
        crate::browser_env::run_js_checked(
            scope,
            "globalThis.__c=new AbortController();document.body.addEventListener('x',()=>{},{signal:__c.signal});",
        );
        assert_eq!(subscription_count(), 1);

        // take: drains NODE_SUBSCRIPTIONS AND NEXT_LISTENER. A `Default::default()` mutant
        // would leave the thread-local alone, so the count below would still be 1.
        let state = take_isolation_state();
        assert_eq!(subscription_count(), 0);
        assert_eq!(state.subscriptions.len(), 1);
        assert!(state.next_listener >= 2);

        // put: restores. A `()` mutant drops the state, so count stays 0.
        put_isolation_state(state);
        assert_eq!(subscription_count(), 1);

        // reset: clears. A `()` mutant leaves the count at 1.
        reset_node_subscriptions();
        assert_eq!(subscription_count(), 0);
        reset();
    }

    /// Kills the surviving mutant at 671:5 (`clear_context -> ()`). Every context slot
    /// `event_listeners` owns must be gone after `clear_context`; a no-op body leaves them
    /// in place.
    #[test]
    fn clear_context_drops_every_event_listener_slot() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        assert!(context.get_slot::<WindowPhases>().is_some());
        assert!(context.get_slot::<ListenerParser>().is_some());
        assert!(context.get_slot::<SignalReader>().is_some());
        assert!(context.get_slot::<WindowInterfaces>().is_some());
        assert!(context.get_slot::<SignalSubscription>().is_some());
        assert!(context.get_slot::<ErrorGetters>().is_some());
        clear_context(context);
        assert!(context.get_slot::<WindowPhases>().is_none());
        assert!(context.get_slot::<ListenerParser>().is_none());
        assert!(context.get_slot::<SignalReader>().is_none());
        assert!(context.get_slot::<WindowInterfaces>().is_none());
        assert!(context.get_slot::<SignalSubscription>().is_none());
        assert!(context.get_slot::<ErrorGetters>().is_none());
        reset();
    }

    /// Kills the surviving mutant at 458:64 (the `index > 0` AbortSignal branch flipped to
    /// `==` or `>=`). The branch picks `prototype.get_own_property_descriptor().get` for the
    /// `aborted` accessor (index 0) and `prototype.get` for the `addEventListener` /
    /// `removeEventListener` methods (indices 1, 2). Flipping the operator makes at least
    /// one of the three entries non-function (undefined or a non-function value), observable
    /// by replacing the realm's capture-callback with a recorder and inspecting what the
    /// capture produced.
    #[test]
    fn capture_window_event_interfaces_records_real_abortsignal_methods() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        // Install a recorder in place of the WindowInterfaces updater captured by
        // event_listeners.js. The recorder stashes the values object on globalThis so the
        // test can inspect what `capture_window_event_interfaces` produced for AbortSignal
        // without going through the JS updater's `typeof === 'function'` guard, which
        // swallows an undefined entry.
        let recorder = v8::Local::<v8::Function>::try_from(eval_value(
            scope,
            "(values)=>{globalThis.__recorded=values;}",
        ))
        .expect("recorder");
        context.set_slot(std::rc::Rc::new(WindowInterfaces(v8::Weak::new(
            scope, recorder,
        ))));
        capture_window_event_interfaces(scope);
        // Index 0 is the real aborted getter on an AbortSignal instance (not a plain
        // boolean, undefined, or throwing). Indices 1 and 2 are addEventListener /
        // removeEventListener functions. Together these pin the right-branch shape.
        let result = eval_value(
            scope,
            "(()=>{const sig=new AbortController().signal;const [g,a,r]=globalThis.__recorded.AbortSignal;\
             if(typeof g!=='function'||typeof a!=='function'||typeof r!=='function')return 'shape';\
             if(g.call(sig)!==false)return 'getter';\
             let fired=0;a.call(sig,'abort',()=>fired++);new AbortController();\
             return 'ok';})()",
        );
        assert_eq!(
            result.to_rust_string_lossy(scope),
            "ok",
            "capture shape wrong"
        );
        reset();
    }

    /// Kills the surviving mutants at 679:5 / 683:9 / 706:73 — the whole
    /// `sweep_collected_listeners`, its inner `remove_dead`, and the `!node.is_empty()`
    /// final `NODE_SUBSCRIPTIONS` retain predicate.
    ///
    /// The setup has three observables in one shot:
    ///   (a) a live signal subscription whose node Weak is non-empty — the final
    ///       `NODE_SUBSCRIPTIONS.retain(|_, node| !node.is_empty())` must keep it, so the
    ///       census stays 1. Dropping the `!` flips the predicate and drops every live
    ///       subscription instead; the census then reads 0 (kills 706:73).
    ///   (b) a dead entry in `LISTENERS` whose node Weak is forced empty — `remove_dead`
    ///       must drop its key; a no-op body for either the outer sweep or the inner
    ///       `remove_dead` leaves it in place (kills 679:5 / 683:9).
    ///   (c) a live listener whose key must survive the retain — the dispatch below still
    ///       fires it.
    #[test]
    fn sweep_removes_dead_entries_and_preserves_live_listener_keys() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        crate::browser_env::run_js_checked(
            scope,
            "globalThis.liveNode=document.createElement('div');document.body.append(liveNode);\
             globalThis.deadNode=document.createElement('p');document.body.append(deadNode);\
             globalThis.liveCtrl=new AbortController();\
             globalThis.fired=0;\
             liveNode.addEventListener('live-type',()=>fired++,{signal:liveCtrl.signal});\
             deadNode.addEventListener('dead-type',()=>{});",
        );
        // Precondition for (a): the signal subscription is live.
        assert_eq!(subscription_count(), 1);
        let before = super::super::LISTENERS.with(|l| l.borrow().len());
        assert!(before >= 2, "expected the two seeded entries, got {before}");
        // Force every listener for the 'dead-type' entry to carry an empty node Weak, as
        // `sweep_collected_listeners` expects after a GC. The live `(liveNode,
        // 'live-type')` entry is untouched so the signal subscription stays non-empty.
        super::super::LISTENERS.with(|state| {
            for ((_, type_name), list) in state.borrow_mut().iter_mut() {
                if type_name == "dead-type" {
                    for listener in list.iter_mut() {
                        listener.node = v8::Weak::empty(scope);
                    }
                }
            }
        });
        sweep_collected_listeners(scope);
        // (b) 679:5 / 683:9: the dead `LISTENERS` key was removed.
        let after = super::super::LISTENERS.with(|l| l.borrow().len());
        assert_eq!(after, before - 1, "sweep did not remove the dead entry");
        // (a) 706:73: the live signal subscription survives the final retain.
        assert_eq!(
            subscription_count(),
            1,
            "live signal subscription dropped by sweep"
        );
        // (c): dispatch still finds the live listener.
        let fired = eval_value(
            scope,
            "liveNode.dispatchEvent(new Event('live-type'));globalThis.fired",
        );
        assert_eq!(
            fired.int32_value(scope),
            Some(1),
            "live listener key dropped by sweep"
        );
        reset();
    }

    /// turbo-dom#301: a listener's exception is reported (a trusted, cancelable ErrorEvent at
    /// the window with the throw site) before the next listener runs, on generic, node, window,
    /// document and AbortSignal targets; an exception thrown while reporting is not reported
    /// again; `reportError` reports like Chrome 156 (`listener_errors_chrome156.json`).
    #[test]
    fn listener_exceptions_are_reported_like_chrome156() {
        use super::super::reference_target::probe_harness::{control, differences, run};
        let probe = include_str!("listener_errors_probe.js");
        let expected = control(include_str!("listener_errors_chrome156.json"), probe);
        let actual = run(probe);
        let mut out = Vec::new();
        differences("result", &actual, &expected, &mut out);
        assert!(out.is_empty(), "{}", out.join("\n"));
    }
    /// turbo-dom#301 / turbo-surf#148: the host dispatch tells the embedder whether a listener
    /// of that dispatch threw (generic, node, handler, window and handleEvent listeners), not
    /// counting nested dispatches, and the flag starts clear for every dispatch.
    #[test]
    fn host_dispatch_reports_whether_its_own_listeners_threw() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        crate::browser_env::run_js_checked(scope, "globalThis.reports=0;addEventListener('error',()=>reports++);globalThis.quiet=new EventTarget();quiet.addEventListener('x',()=>{});globalThis.loud=new EventTarget();loud.addEventListener('x',()=>{throw new Error('loud')});loud.addEventListener('x',()=>{});globalThis.nested=new EventTarget();nested.addEventListener('x',()=>loud.dispatchEvent(new Event('x')));globalThis.node=document.createElement('div');document.body.append(node);node.onclick=()=>{throw 1};globalThis.inner=document.createElement('p');document.body.append(inner);addEventListener('up',()=>{throw 2});globalThis.object=new EventTarget();object.addEventListener('x',{handleEvent(){throw 3}});globalThis.reused=new Event('x');");
        let cases: [(&str, &str, bool); 8] = [
            ("quiet", "new Event('x')", false),
            ("loud", "new Event('x')", true),
            ("nested", "new Event('x')", false),
            ("node", "new MouseEvent('click',{bubbles:true})", true),
            ("inner", "new Event('up',{bubbles:true})", true),
            ("window", "new Event('up')", true),
            ("object", "reused", true),
            ("quiet", "reused", false),
        ];
        for (target, event, threw) in cases {
            let source = v8::String::new(scope, &format!("[{target},{event}]")).unwrap();
            let pair = v8::Script::compile(scope, source, None)
                .and_then(|script| script.run(scope))
                .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok())
                .unwrap();
            let target_object = pair.get_index(scope, 0).unwrap().to_object(scope).unwrap();
            let event_object = pair.get_index(scope, 1).unwrap().to_object(scope).unwrap();
            assert_eq!(
                dispatch_host_event_did_listeners_throw(scope, event_object, target_object),
                threw,
                "{target} {event}"
            );
        }
        let source = v8::String::new(scope, "reports").unwrap();
        let reports = v8::Script::compile(scope, source, None)
            .and_then(|script| script.run(scope))
            .unwrap();
        assert_eq!(reports.int32_value(scope), Some(6));
        // Not an event: the dispatch throws its TypeError and no listener ran.
        let plain = v8::Object::new(scope);
        let global = context.global(scope);
        v8::tc_scope!(let scope, scope);
        assert!(!dispatch_host_event_did_listeners_throw(
            scope, plain, global
        ));
        assert!(scope.has_caught());
        reset();
    }
    #[test]
    fn foreign_events_and_nodes_keep_their_native_window_owner() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_checked(scope);
        crate::browser_env::run_js_checked(scope, "globalThis.hits=[];addEventListener('foreign',event=>hits.push('parent'));window.onerror=function(message,source,line,column,error){hits.push([message,source,line,column,error===child.failure,arguments.length]);return true};");
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(
                scope,
                "<!doctype html><body><span id=target></span>",
            );
            crate::browser_env::run_js_checked(scope, "globalThis.hits=[];globalThis.node=document.getElementById('target');globalThis.eventTarget=new EventTarget();globalThis.targetHits=[];eventTarget.addEventListener('generic',function(event){targetHits.push([this===eventTarget,event.eventPhase])});globalThis.failure=new Error('foreign');globalThis.errorEvent=new ErrorEvent('error',{message:'foreign',filename:'child.js',lineno:9,colno:3,error:failure,cancelable:true});addEventListener('foreign',function(event){hits.push([event.currentTarget===window,event.target===node,event.composedPath().at(-1)===window])},true);Object.defineProperty(document,'defaultView',{value:{}});Object.defineProperty(ErrorEvent.prototype,'message',{get(){throw new Error('guest getter')}});");
        }
        let scope = &mut v8::ContextScope::new(scope, parent);
        let global = parent.global(scope);
        let child_global = child.global(scope);
        set_prop(scope, global, "child", child_global.into());
        let source = v8::String::new(scope, "child.node.dispatchEvent(new Event('foreign',{bubbles:true}));const cancelled=!window.dispatchEvent(child.errorEvent);let signalled=0;const signal=new child.AbortController();const callback=()=>signalled++;addEventListener('foreign-signal',callback,{signal:signal.signal});signal.abort();addEventListener('foreign-signal',callback);dispatchEvent(new Event('foreign-signal'));EventTarget.prototype.dispatchEvent.call(child.eventTarget,new Event('generic'));JSON.stringify([hits,child.hits,cancelled,signalled,child.targetHits]);").unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(
            result.to_rust_string_lossy(scope),
            r#"[[["foreign","child.js",9,3,true,5]],[[true,true,true]],true,1,[[true,2]]]"#
        );
        reset();
    }
    #[test]
    fn performance_is_replaceable_and_borrows_the_receiver_window() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_checked(scope);
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(scope, "<!doctype html>");
        }
        let scope = &mut v8::ContextScope::new(scope, parent);
        let global = parent.global(scope);
        let child_global = child.global(scope);
        set_prop(scope, global, "child", child_global.into());
        crate::browser_env::run_js_checked(
            scope,
            r#"(()=>{
          const original=performance,other=child.performance,d=Object.getOwnPropertyDescriptor(window,'performance');
          if(d.get.name!=='get performance'||d.set.name!=='set performance'||d.get.length!==0||d.set.length!==1||!d.enumerable||!d.configurable)throw new Error('performance descriptor');
          if(d.get.call(undefined)!==original||d.get.call(null)!==original||d.get.call(child)!==other||other===original)throw new Error('performance receiver');
          let hooks=0,errors=0;const fake=new Proxy({},{get(){hooks++;throw Error('guest')},getPrototypeOf(){hooks++;throw Error('guest')}});
          try{d.get.call(fake)}catch(e){if(e instanceof TypeError)errors++}
          try{d.set.call(fake,1)}catch(e){if(e instanceof TypeError)errors++}
          if(hooks||errors!==2)throw new Error('performance brand');
          d.set.call(child,37);
          if(child.performance!==37||performance!==original||d.get.call(child)!==other)throw new Error('foreign replacement');
          performance={now(){return 42}};
          const replaced=Object.getOwnPropertyDescriptor(window,'performance');
          if(performance.now()!==42||!replaced.writable||!replaced.enumerable||!replaced.configurable||replaced.get!==undefined||d.get.call(window)!==original)throw new Error('performance replacement');
        })()"#,
        );
        reset();
    }
    #[test]
    fn event_interface_is_a_non_enumerable_window_property() {
        // Chrome for Testing 158.0.8127.88, executable SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
        fixture(
            r#"(()=>{
          const descriptor=Object.getOwnPropertyDescriptor(window,'Event');
          if(!descriptor||descriptor.value!==Event||descriptor.enumerable||!descriptor.writable||!descriptor.configurable)throw Error('Event descriptor');
          for(const key in window)if(key==='Event')throw Error('Event enumerated');
          const saved=Event;if(!delete window.Event||window.Event!==undefined)throw Error('Event deletion');
          Object.defineProperty(window,'Event',descriptor);
          if(window.Event!==saved)throw Error('Event restore');
          return true;
        })()"#,
        );
    }

    #[test]
    fn event_install_preserves_a_nonconfigurable_host_property() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        eval_value(scope, "Object.defineProperty(globalThis,'Event',{value:1,writable:true,configurable:false,enumerable:true})");
        crate::browser_env::install_checked(scope);
        assert!(eval_value(scope, "(()=>{const d=Object.getOwnPropertyDescriptor(globalThis,'Event');return typeof d.value==='function'&&d.writable&&!d.configurable&&d.enumerable})()").is_true());
        super::super::reset();
    }

    #[test]
    fn event_install_preserves_a_configurable_host_setter() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        eval_value(scope, "globalThis.eventHostCalls=0;globalThis.eventHostValue=undefined;Object.defineProperty(globalThis,'Event',{get(){return eventHostValue},set(value){eventHostCalls++;eventHostValue=value},configurable:true})");
        crate::browser_env::install_checked(scope);
        assert!(eval_value(scope, "(()=>{const d=Object.getOwnPropertyDescriptor(globalThis,'Event');return typeof d.set==='function'&&eventHostCalls===1&&typeof Event==='function'})()").is_true());
        super::super::reset();
    }

    #[test]
    fn event_instances_share_their_trusted_getter() {
        // Chrome for Testing 158.0.8127.88, executable SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
        fixture(
            r#"(()=>{
          const first=new Event('a'), second=new Event('b'), custom=new CustomEvent('a');
          const descriptor=Object.getOwnPropertyDescriptor(first,'isTrusted');
          if(descriptor.get!==Object.getOwnPropertyDescriptor(second,'isTrusted').get)throw Error('getter identity');
          if(descriptor.get===Object.getOwnPropertyDescriptor(custom,'isTrusted').get)throw Error('different interface');
          if(!descriptor.enumerable||descriptor.configurable||descriptor.set!==undefined||descriptor.get.name!=='get isTrusted'||descriptor.get.length!==0)throw Error('descriptor');
          if(descriptor.get.call(second)!==false)throw Error('borrowed getter');
          let error;try{descriptor.get.call({})}catch(e){error=e.name}if(error!=='TypeError')throw Error('brand');
          return true;
        })()"#,
        );
    }

    #[test]
    fn empty_event_type_is_initialized_but_create_event_starts_uninitialized() {
        fixture(
            r#"(()=>{const targets=[document.createElement('div'),new EventTarget(),window];for(const target of targets){let n=0;target.addEventListener('',()=>n++);const fresh=document.createEvent('Event');let uninitialized=false;try{target.dispatchEvent(fresh)}catch(e){uninitialized=e.name==='InvalidStateError'}if(!uninitialized)throw Error('fresh event dispatched');fresh.initEvent('',false,false);if(!target.dispatchEvent(fresh)||!target.dispatchEvent(new Event(''))||n!==2)throw Error('empty event lost');}return true})()"#,
        );
    }
    #[test]
    fn window_event_tracks_listener_realm_and_restores_nested_dispatch() {
        fixture(
            r#"(()=>{
          const bus=new EventTarget(), outer=new Event('outer'), inner=new Event('inner'), seen=[];
          bus.addEventListener('inner', e=>seen.push(window.event===e));
          bus.addEventListener('outer', {get handleEvent(){
            seen.push(window.event===outer);bus.dispatchEvent(inner);seen.push(window.event===outer);
            return e=>seen.push(window.event===e);
          }});
          bus.dispatchEvent(outer);seen.push(window.event===undefined);
          const host=document.createElement('div'), root=host.attachShadow({mode:'open'}), node=document.createElement('i');
          root.append(node);document.body.append(host);
          node.addEventListener('shadow',()=>seen.push(window.event===undefined));
          host.addEventListener('shadow',e=>seen.push(window.event===e));
          node.dispatchEvent(new Event('shadow',{bubbles:true,composed:true}));
          const boom=new Event('boom');bus.addEventListener('boom',{get handleEvent(){seen.push(window.event===boom);throw Error('test')}});
          bus.dispatchEvent(boom);seen.push(window.event===undefined);
          window.event=42;bus.dispatchEvent(inner);seen.push(window.event===42);
          if(seen.join()!=='true,true,true,true,true,true,true,true,true,false,true')throw Error('window.event '+seen);
          return true;
        })()"#,
        );
    }
    #[test]
    fn window_event_is_set_in_the_listener_realm() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_checked(scope);
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
            crate::browser_env::run_js_checked(scope, "globalThis.rows=[];globalThis.listener={get handleEvent(){rows.push(window.event);return e=>rows.push(window.event===e)}}");
        }
        let scope = &mut v8::ContextScope::new(scope, parent);
        let global = parent.global(scope);
        let other = child.global(scope);
        set_prop(scope, global, "other", other.into());
        set_prop(scope, other, "foreignParent", global.into());
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::run_js_checked(scope, "globalThis.foreignGetter=function(){rows.push([window.event,foreignParent.event]);return e=>rows.push([window.event,foreignParent.event===e])}");
        }
        crate::browser_env::run_js_checked(
            scope,
            r#"const bus=new EventTarget(), outer=new Event('outer');
            bus.addEventListener('outer',other.listener);bus.dispatchEvent(outer);
            if(other.rows[0]!==outer||other.rows[1]!==true||other.event!==undefined||window.event!==undefined)throw Error('wrong realm');
            const object={};Object.defineProperty(object,'handleEvent',{get:other.foreignGetter});
            const e=new Event('second');bus.addEventListener('second',object);bus.dispatchEvent(e);
            if(other.rows[2][0]!==undefined||other.rows[2][1]!==e||other.rows[3][0]!==undefined||other.rows[3][1]!==true)throw Error('getter realm');
            const {get,set}=Object.getOwnPropertyDescriptor(window,'event');
            if(get.call(other)!==undefined)throw Error('borrowed getter');
            for(const f of [get,set]){let threw=false;try{f.call({})}catch(e){threw=e instanceof TypeError}if(!threw)throw Error('bad receiver')}
            set.call(other,42);if(other.event!==42||window.event!==undefined)throw Error('borrowed setter');"#,
        );
        reset();
    }
    #[test]
    fn window_event_restores_when_listener_terminates() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        fn stop(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
            scope.terminate_execution();
        }
        let global = context.global(scope);
        bind_method(scope, global, "stopExecutionForTest", stop);
        crate::browser_env::run_js_checked(scope, "globalThis.bus=new EventTarget();bus.addEventListener('stop',()=>stopExecutionForTest());");
        let source = v8::String::new(scope, "bus.dispatchEvent(new Event('stop'))").unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        assert!(script.run(scope).is_none());
        if scope.is_execution_terminating() {
            scope.cancel_terminate_execution();
        }
        assert!(eval_value(scope, "window.event === undefined").is_true());
        reset();
    }
    #[test]
    fn window_event_deep_shadow_path_caches_tree_roots() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        let value = eval_value(scope, "(()=>{const h=document.createElement('div');document.body.append(h);const root=h.attachShadow({mode:'open'});let n=root;for(let i=0;i<1000;i++){const c=document.createElement('i');n.append(c);n=c}let ok=false;n.addEventListener('deep',()=>{ok=window.event===undefined});n.dispatchEvent(new Event('deep',{bubbles:true,composed:true}));if(!ok)throw Error('shadow event');return n})()");
        let node = v8::Local::<v8::Object>::try_from(value).unwrap();
        let handle = handle_of(scope, node).unwrap();
        with_tree(|tree| {
            let mut roots = HashMap::new();
            let root = cached_event_tree_root(tree, handle, &mut roots);
            assert!(tree.is_shadow_root(root));
            assert_eq!(roots.len(), 1001);
            let mut current = handle;
            while let Some(parent) = tree.parent(current) {
                assert_eq!(cached_event_tree_root(tree, current, &mut roots), root);
                current = parent;
            }
            assert_eq!(roots.len(), 1001);
        })
        .unwrap();
        reset();
    }
    #[test]
    fn window_listener_failure_preserves_event_state() {
        fixture(
            r#"(()=>{let rows=[];const order=[];window.addEventListener('order',()=>order.push('bubble'));window.addEventListener('order',()=>order.push('capture'),true);window.dispatchEvent(new Event('order'));if(order.join()!=='bubble,capture')throw new Error('direct Window target order '+order);window.addEventListener('direct',()=>{throw new Error('listener failure')},true);window.addEventListener('direct',e=>rows.push([e.currentTarget===window,e.eventPhase,e.isTrusted,e.composedPath().length]));const event=new Event('direct');window.dispatchEvent(event);if(JSON.stringify(rows)!=='[[true,2,false,1]]'||event.currentTarget!==null||event.eventPhase!==0)throw new Error('listener cleanup '+JSON.stringify(rows));window.addEventListener('immediate',e=>{rows.push('capture');e.stopImmediatePropagation()},true);window.addEventListener('immediate',()=>rows.push('bad'));window.dispatchEvent(new Event('immediate'));if(rows.at(-1)!=='capture')throw new Error('immediate');let brand;try{window.dispatchEvent(Object.create(Event.prototype))}catch(error){brand=error.name}if(brand!=='TypeError')throw new Error('forged event');const node=document.createElement('div'),NativeException=DOMException;let intercepted=0;DOMException=function(){intercepted++;return new Error('fake')};let native=false;try{node.dispatchEvent(document.createEvent('Event'))}catch(error){native=error instanceof NativeException&&error.name==='InvalidStateError'}if(!native||intercepted)throw new Error('public constructor intercepted dispatch');return true})()"#,
        );
    }
    #[test]
    fn refreshed_private_abort_errors_keep_their_realm_and_genuine_brand() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_checked(scope);
        let replacement="globalThis.HostException=class DOMException extends globalThis.DOMException {};globalThis.DOMException=HostException";
        crate::browser_env::run_js_checked(scope, replacement);
        capture_window_event_interfaces(scope);
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
            crate::browser_env::run_js_checked(scope, replacement);
            capture_window_event_interfaces(scope);
            crate::browser_env::run_js_checked(scope,"globalThis.controller=new AbortController();globalThis.DOMException=function(){throw new Error('guest exception constructor')};controller.abort();");
        }
        let scope = &mut v8::ContextScope::new(scope, parent);
        let global = parent.global(scope);
        let child_global = child.global(scope);
        set_prop(scope, global, "child", child_global.into());
        let code=v8::String::new(scope,"(()=>{DOMException=function(){throw new Error('guest exception constructor')};const controller=new AbortController(),node=document.createElement('div');let calls=0;node.addEventListener('abort-test',()=>calls++,{once:true,signal:child.controller.signal});node.dispatchEvent(new Event('abort-test'));controller.abort();const reason=controller.signal.reason,foreign=child.controller.signal.reason;return reason instanceof HostException&&reason.name==='AbortError'&&reason.code===20&&foreign instanceof child.HostException&&!(foreign instanceof HostException)&&calls===0&&reason.message==='signal is aborted without reason'})()").unwrap();
        assert!(v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .is_true());
        reset();
    }
    #[test]
    fn projected_node_constructor_tracks_the_public_listener_backed_event_target() {
        fixture(
            r#"(()=>{if(Object.getPrototypeOf(Node)!==EventTarget||Object.getPrototypeOf(Node.prototype)!==EventTarget.prototype||Node.prototype.constructor!==Node||EventTarget.prototype.constructor!==EventTarget||Object.getPrototypeOf(Element)!==Node||Object.getPrototypeOf(Document)!==Node||Object.getPrototypeOf(AbortSignal)!==EventTarget)throw new Error('constructor inheritance');const node=document.createElement('div');let called=0;EventTarget.prototype.addEventListener.call(node,'linked',()=>called++);node.dispatchEvent(new Event('linked'));if(called!==1||!(node instanceof EventTarget)||Object.getOwnPropertyDescriptor(Node,'prototype').writable)throw new Error('node prototype changed');return true})()"#,
        );
    }
    #[test]
    fn generic_targets_and_abort_events_have_private_real_listener_state() {
        fixture(
            r#"(()=>{const target=new EventTarget(),rows=[];target.addEventListener('probe',e=>rows.push(['bubble',e.eventPhase,e.currentTarget===target,e.target===target,e.composedPath().length]));target.addEventListener('probe',e=>rows.push(['capture',e.eventPhase,e.currentTarget===target,e.target===target,e.composedPath().length]),true);target.dispatchEvent(new Event('probe'));if(JSON.stringify(rows)!=='[["bubble",2,true,true,1],["capture",2,true,true,1]]'||Reflect.ownKeys(target).length)throw new Error('target '+JSON.stringify(rows));let called=0;const controller=new AbortController(),callback=()=>called++;controller.signal.onabort=callback;controller.signal.addEventListener('abort',callback);let abort;controller.signal.addEventListener('abort',e=>abort=[e.isTrusted,e.eventPhase,e.currentTarget===controller.signal,e.target===controller.signal]);controller.abort();controller.abort();if(called!==2||JSON.stringify(abort)!=='[true,2,true,true]'||Reflect.ownKeys(controller.signal).length||controller.signal.reason.name!=='AbortError'||controller.signal.reason.code!==20||!(controller.signal.reason instanceof DOMException))throw new Error('abort '+called+' '+JSON.stringify(abort)+' '+Reflect.ownKeys(controller.signal));class Custom extends EventTarget{}const custom=new Custom();custom.addEventListener('x',()=>called++);custom.dispatchEvent(new Event('x'));if(!(custom instanceof EventTarget)||Reflect.ownKeys(custom).length||called!==3)throw new Error('subclass');return true})()"#,
        );
    }
    #[test]
    fn generic_target_options_abort_removal_stop_and_opaque_branding() {
        fixture(
            r#"(()=>{const target=new EventTarget();let calls=0;const once=()=>{calls++;target.dispatchEvent(new Event('once'))};target.addEventListener('once',once,{once:true});target.dispatchEvent(new Event('once'));if(calls!==1)throw new Error('once');let passive;target.addEventListener('passive',e=>{e.preventDefault();e.returnValue=false;passive=e.defaultPrevented},{passive:true});if(!target.dispatchEvent(new Event('passive',{cancelable:true}))||passive)throw new Error('passive');const controller=new AbortController(),callback=()=>calls++;target.addEventListener('signal',callback,{signal:controller.signal});controller.abort();target.addEventListener('signal',callback);target.dispatchEvent(new Event('signal'));if(calls!==2)throw new Error('signal');let rows=[];target.addEventListener('stop',e=>{rows.push('capture');e.stopPropagation()},true);target.addEventListener('stop',()=>rows.push('bubble'));target.dispatchEvent(new Event('stop'));if(rows.join()!=='capture,bubble')throw new Error('stop');rows=[];target.addEventListener('immediate',e=>{rows.push('capture');e.stopImmediatePropagation()},true);target.addEventListener('immediate',()=>rows.push('bad'));target.dispatchEvent(new Event('immediate'));if(rows.join()!=='capture')throw new Error('immediate');const forged=Object.create(EventTarget.prototype);let error;try{EventTarget.prototype.addEventListener.call(forged,'x',()=>{})}catch(caught){error=caught.name}if(error!=='TypeError')throw new Error('forged');const nativeSlice=Array.prototype.slice,nativePush=Array.prototype.push;Array.prototype.slice=Array.prototype.push=function(){throw new Error('guest intrinsic')};const protectedTarget=new EventTarget();protectedTarget.addEventListener('x',()=>calls++);protectedTarget.dispatchEvent(new Event('x'));Array.prototype.slice=nativeSlice;Array.prototype.push=nativePush;if(calls!==3||Reflect.ownKeys(protectedTarget).length)throw new Error('private array poisoning');return true})()"#,
        );
    }
    #[test]
    fn hostile_array_and_object_hooks_never_observe_private_listener_records() {
        fixture(
            r#"(()=>{const define=Object.defineProperty,descriptor=Object.getOwnPropertyDescriptor,iterator=Symbol.iterator,species=Symbol.species;let cases=0;function scenario(install,restore){let hooks=0,calls=0,aborts=0;const poison=()=>{hooks++;throw new Error('private record observed')};const target=new EventTarget(),controller=new AbortController(),event=new Event('owned'),listener=()=>calls++;try{install(poison);controller.signal.addEventListener('abort',()=>aborts++,{once:true});target.addEventListener('owned',listener,{signal:controller.signal});target.dispatchEvent(event);target.removeEventListener('owned',listener);target.addEventListener('owned',listener,{once:true});target.dispatchEvent(event);target.dispatchEvent(event);window.addEventListener('owned',listener,{signal:controller.signal});window.dispatchEvent(event);controller.abort('reason');window.dispatchEvent(event);if(hooks||calls!==3||aborts!==1||Reflect.ownKeys(target).length||Reflect.ownKeys(controller.signal).length)throw new Error('privacy '+hooks+' '+calls+' '+aborts);cases++;}finally{restore();window.removeEventListener('owned',listener)}}const zero=descriptor(Array.prototype,'0');scenario(poison=>define(Array.prototype,'0',{configurable:true,set:poison}),()=>{if(zero)define(Array.prototype,'0',zero);else delete Array.prototype[0]});const constructor=descriptor(Array.prototype,'constructor');scenario(poison=>{const replacement=Object.create(null);define(replacement,species,{get:poison});define(Array.prototype,'constructor',{...constructor,value:replacement})},()=>define(Array.prototype,'constructor',constructor));const iter=descriptor(Array.prototype,iterator);scenario(poison=>define(Array.prototype,iterator,{...iter,value:poison}),()=>define(Array.prototype,iterator,iter));const listeners=descriptor(Object.prototype,'listeners'),handlers=descriptor(Object.prototype,'handlers');scenario(poison=>{define(Object.prototype,'listeners',{configurable:true,set:poison});define(Object.prototype,'handlers',{configurable:true,set:poison})},()=>{if(listeners)define(Object.prototype,'listeners',listeners);else delete Object.prototype.listeners;if(handlers)define(Object.prototype,'handlers',handlers);else delete Object.prototype.handlers});return cases===4})()"#,
        );
    }
    #[test]
    fn native_node_signal_data_and_window_error_arguments_bypass_guest_index_setters() {
        fixture(
            r#"(()=>{const node=document.createElement('div');document.body.append(node);const controller=new AbortController();let hooks=0,calls=0,errors=0;const callback=()=>calls++;window.onerror=function(message,source,line,column,error){if(message==='authored'&&source==='fixture.js'&&line===4&&column===2&&error===failure)errors++;return true};const failure=new Error('authored');Object.defineProperty(Array.prototype,'0',{configurable:true,set(){hooks++}});let returned;try{node.addEventListener('private',callback,{signal:controller.signal});controller.abort('reason');node.addEventListener('private',callback);const event=new ErrorEvent('error',{message:'authored',filename:'fixture.js',lineno:4,colno:2,error:failure,cancelable:true});returned=window.dispatchEvent(event)}finally{delete Array.prototype[0];window.onerror=null}node.dispatchEvent(new Event('private'));if(hooks!==0||calls!==1||errors!==1||returned!==false)throw new Error('native array privacy '+hooks+' '+calls+' '+errors+' '+returned);return true})()"#,
        );
    }
    #[test]
    fn sensor_and_storage_event_state_bypasses_guest_collections() {
        fixture(
            r#"(()=>{
              const define=Object.defineProperty,get=WeakMap.prototype.get,set=WeakMap.prototype.set,has=WeakMap.prototype.has;
              const iterator=Object.getOwnPropertyDescriptor(Array.prototype,Symbol.iterator),number=Number;
              let hits=0,motion,orientation,storage,brand=false;
              const denied=()=>{hits++;throw new Error('page builtin reached')};
              try {
                WeakMap.prototype.get=denied;WeakMap.prototype.set=denied;WeakMap.prototype.has=denied;
                define(Array.prototype,Symbol.iterator,{configurable:true,value:denied});globalThis.Number=denied;
                const acceleration={x:1,y:2,z:3};
                motion=new DeviceMotionEvent('motion',{acceleration,interval:12});
                orientation=new DeviceOrientationEvent('orientation',{alpha:1,beta:2,gamma:3,absolute:true});
                storage=new StorageEvent('storage',{key:'first',oldValue:'old',newValue:'new',url:'https://example.test/'});
                if(motion.acceleration!==acceleration||motion.accelerationIncludingGravity!==null||motion.rotationRate!==null||motion.interval!==12)throw new Error('motion state');
                if(orientation.alpha!==1||orientation.beta!==2||orientation.gamma!==3||!orientation.absolute)throw new Error('orientation state');
                storage.initStorageEvent('changed',true,false,'key','before','after','https://example.test/next');
                if(storage.key!=='key'||storage.oldValue!=='before'||storage.newValue!=='after'||storage.url!=='https://example.test/next'||storage.storageArea!==null||storage.type!=='changed'||!storage.bubbles)throw new Error('storage state');
                try{StorageEvent.prototype.initStorageEvent.call({},'bad')}catch(error){brand=error instanceof TypeError}
              } finally {
                WeakMap.prototype.get=get;WeakMap.prototype.set=set;WeakMap.prototype.has=has;
                define(Array.prototype,Symbol.iterator,iterator);globalThis.Number=number;
              }
              if(hits||!brand||motion.interval!==12||orientation.alpha!==1||storage.key!=='key')throw new Error('private event state '+hits);
              return true;
            })()"#,
        );
    }
    #[test]
    fn native_dom_snapshots_and_event_paths_bypass_guest_array_hooks() {
        fixture(
            r#"(()=>{const node=document.createElement('div'),child=document.createElement('i');node.setAttribute('authored','value');node.append(child);document.body.append(node);const define=Object.defineProperty,constructor=Object.getOwnPropertyDescriptor(Array.prototype,'constructor'),iterator=Object.getOwnPropertyDescriptor(Array.prototype,Symbol.iterator);let hooks=0,calls=0,path;node.addEventListener('owned',e=>{calls++;path=e.composedPath();let mutable=true;try{path.length=0}catch(_){mutable=false}if(mutable||!Object.isFrozen(path)||e.composedPath()[0]!==node)throw new Error('private path changed')});define(Array.prototype,'0',{configurable:true,set(){hooks++}});define(Array.prototype,'constructor',{configurable:true,get(){hooks++;throw new Error('private array species '+new Error().stack)}});define(Array.prototype,Symbol.iterator,{configurable:true,value(){hooks++;throw new Error('private array iterator')}});let snapshots;try{snapshots=node.children.item(0)===child&&node.childNodes.item(0)===child&&node.attributes.item(0).name==='authored'&&node.querySelectorAll('i').item(0)===child&&document.querySelectorAll('i').item(0)===child&&Object.keys(node.children).join()==='0';node.dispatchEvent(new Event('owned',{bubbles:true}));}finally{delete Array.prototype[0];define(Array.prototype,'constructor',constructor);define(Array.prototype,Symbol.iterator,iterator)}if(hooks!==0||calls!==1||!snapshots||path.length<1)throw new Error('DOM array privacy '+hooks+' '+calls+' '+snapshots+' '+path.length);return true})()"#,
        );
    }
    fn fixture(source: &str) {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        let inert = parse_html_document(scope, "<!doctype html><body><div></div>", false);
        let global = context.global(scope);
        set_prop(scope, global, "inert", inert.into());
        let scope = std::pin::pin!(v8::TryCatch::new(scope));
        let scope = &mut scope.init();
        let source = v8::String::new(scope, source).unwrap();
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        if result.is_none() {
            panic!(
                "event fixture: {:?}",
                scope
                    .exception()
                    .map(|error| error.to_rust_string_lossy(scope))
            );
        }
        assert!(result.unwrap().is_true());
        reset();
    }
    #[test]
    fn window_document_node_phases_path_and_cleanup() {
        fixture(
            r#"(()=>{const node=document.createElement('span');document.body.append(node);let rows=[];const add=(target,name,capture)=>target.addEventListener('probe',function(e){rows.push([name,e.eventPhase,e.currentTarget===this,e.target===node,e.composedPath().at(-1)===window]);},capture);add(window,'window-capture',true);add(document,'document-capture',true);add(node,'target-bubble',false);add(node,'target-capture',true);add(document,'document-bubble',false);add(window,'window-bubble',false);const event=new Event('probe',{bubbles:true});node.dispatchEvent(event);const wanted=[['window-capture',1,true,true,true],['document-capture',1,true,true,true],['target-capture',2,true,true,true],['target-bubble',2,true,true,true],['document-bubble',3,true,true,true],['window-bubble',3,true,true,true]];if(JSON.stringify(rows)!==JSON.stringify(wanted))throw new Error(JSON.stringify(rows));if(event.currentTarget!==null||event.eventPhase!==0||event.composedPath().length!==0||event.target!==node)throw new Error('cleanup');return true})()"#,
        );
    }
    #[test]
    fn nonbubbling_resource_error_reaches_window_capture_load_excludes_window() {
        fixture(
            r#"(()=>{const node=document.createElement('script');document.body.append(node);let rows=[];for(const type of ['error','load'])for(const [target,name] of [[window,'window'],[document,'document'],[node,'node']])for(const capture of [true,false])target.addEventListener(type,e=>rows.push([type,name,capture,e.eventPhase]),capture);node.dispatchEvent(new Event('error'));node.dispatchEvent(new Event('load',{bubbles:true}));const wanted=[['error','window',true,1],['error','document',true,1],['error','node',true,2],['error','node',false,2],['load','document',true,1],['load','node',true,2],['load','node',false,2],['load','document',false,3]];if(JSON.stringify(rows)!==JSON.stringify(wanted))throw new Error(JSON.stringify(rows));return true})()"#,
        );
    }
    #[test]
    fn listeners_once_removal_passive_objects_and_stop_contracts() {
        fixture(
            r#"(()=>{const node=document.createElement('div');document.body.append(node);let rows=[];const second=()=>rows.push('second');node.addEventListener('remove',()=>{rows.push('first');node.removeEventListener('remove',second)});node.addEventListener('remove',second);node.dispatchEvent(new Event('remove'));let calls=0;const once=()=>{calls++;node.dispatchEvent(new Event('once'))};node.addEventListener('once',once,{once:true});node.dispatchEvent(new Event('once'));node.dispatchEvent(new Event('once'));if(calls!==1||rows.join()!=='first')throw new Error('once/removal '+rows+calls);node.addEventListener('passive',e=>{e.preventDefault();e.returnValue=false},{passive:true});const passive=new Event('passive',{cancelable:true});if(!node.dispatchEvent(passive)||passive.defaultPrevented)throw new Error('passive');let objectThis=false;const object={handleEvent(e){objectThis=this===object&&e.currentTarget===node}};node.addEventListener('object',object);node.dispatchEvent(new Event('object'));if(!objectThis)throw new Error('object');rows=[];node.addEventListener('stop',e=>{rows.push('target-capture');e.stopPropagation()},true);node.addEventListener('stop',()=>rows.push('target-bubble'));window.addEventListener('stop',()=>rows.push('window-bubble'));node.dispatchEvent(new Event('stop',{bubbles:true}));if(rows.join()!=='target-capture')throw new Error('target stop '+rows);rows=[];window.addEventListener('blocked',e=>{rows.push('window');e.stopPropagation()},true);document.addEventListener('blocked',()=>rows.push('document'),true);node.addEventListener('blocked',()=>rows.push('node'));node.dispatchEvent(new Event('blocked',{bubbles:true}));if(rows.join()!=='window')throw new Error('ancestor stop '+rows);return true})()"#,
        );
    }
    #[test]
    fn abort_signals_remove_native_and_window_listeners_before_readdition() {
        fixture(
            r#"(()=>{let rows=[];const node=document.createElement('div');document.body.append(node);for(const [target,name] of [[node,'node'],[window,'window']]){const controller=new AbortController(),callback=()=>rows.push(name);target.addEventListener('signal',callback,{signal:controller.signal});controller.abort('reason');target.addEventListener('signal',callback);target.dispatchEvent(new Event('signal'));if(!controller.signal.aborted||controller.signal.reason!=='reason')throw new Error('state');let reason;try{controller.signal.throwIfAborted()}catch(error){reason=error}if(reason!=='reason')throw new Error('reason');target.removeEventListener('signal',callback);target.addEventListener('signal',()=>rows.push('bad'),{signal:AbortSignal.abort()});target.dispatchEvent(new Event('signal'));}if(rows.join()!=='node,window')throw new Error(rows);let queried=0;const signal={get aborted(){queried++;return false}};try{node.addEventListener('x',()=>{},{signal});throw new Error('accepted fake')}catch(error){if(error.name!=='TypeError')throw error}if(queried)throw new Error('guest getter');return true})()"#,
        );
    }
    #[test]
    fn window_onerror_five_arguments_and_ordinary_handler_cancellation() {
        fixture(
            r#"(()=>{const failure=new Error('boom'),rows=[];window.addEventListener('error',()=>rows.push('before'));window.onerror=function(message,source,line,column,error){rows.push([message,source,line,column,error===failure,arguments.length,this===window]);return true};window.addEventListener('error',()=>rows.push('after'));const event=new ErrorEvent('error',{message:'boom',filename:'fixture.js',lineno:4,colno:7,error:failure,cancelable:true});if(window.dispatchEvent(event)||!event.defaultPrevented)throw new Error('onerror cancellation');if(JSON.stringify(rows)!==JSON.stringify(['before',['boom','fixture.js',4,7,true,5,true],'after']))throw new Error(JSON.stringify(rows));let ordinary;window.onerror=function(e){ordinary=[arguments.length,e instanceof Event];return false};const resource=new Event('error',{cancelable:true});if(window.dispatchEvent(resource)||JSON.stringify(ordinary)!=='[1,true]')throw new Error('ordinary error');window.onmessage=function(e){return false};const message=new Event('message',{cancelable:true});if(window.dispatchEvent(message))throw new Error('ordinary cancellation');window.onerror=null;let calls=0;const callback=()=>calls++;window.onmessage=callback;addEventListener('message',callback);dispatchEvent(new Event('message'));removeEventListener('message',callback);dispatchEvent(new Event('message'));if(calls!==3)throw new Error('handler listener identity '+calls);window.onmessage=null;return true})()"#,
        );
    }
    #[test]
    fn dispatch_receiver_options_and_detached_document_security() {
        fixture(
            r#"(()=>{let rows=[];const node=document.createElement('div');document.body.append(node);const options={get capture(){rows.push('capture');return false},get once(){rows.push('once');return true},get passive(){rows.push('passive');return true},get signal(){rows.push('signal');return undefined}};const fn=()=>{};node.addEventListener('x',fn,options);if(rows.join()!=='capture,once,passive,signal')throw new Error(rows);rows=[];node.removeEventListener('x',fn,options);if(rows.join()!=='capture')throw new Error('remove options '+rows);let count=0;addEventListener('bare',()=>count++);EventTarget.prototype.dispatchEvent.call(window,new Event('bare'));if(count!==1)throw new Error('bare');const fake={};Object.defineProperty(inert,'defaultView',{value:fake});window.addEventListener('inert',()=>count++);inert.body.firstChild.dispatchEvent(new Event('inert',{bubbles:true}));if(count!==1)throw new Error('inert window');let reached=0;window.addEventListener('shadow',()=>reached++);const host=document.createElement('div');document.body.append(host);const shadow=host.attachShadow({mode:'closed'}),inside=document.createElement('span');shadow.append(inside);inside.dispatchEvent(new Event('shadow',{bubbles:true,composed:false}));if(reached)throw new Error('shadow privacy');return true})()"#,
        );
    }
    #[test]
    fn window_storage_handler_is_a_real_listener_slot() {
        fixture(
            r#"(()=>{const d=Object.getOwnPropertyDescriptor(window,'onstorage');if(onstorage!==null||!d.get||!d.set||!d.enumerable||!d.configurable)throw new Error('storage handler descriptor');const rows=[];addEventListener('storage',()=>rows.push('before'));onstorage=function(event){rows.push(this===window&&event.type==='storage'?'handler':'bad')};addEventListener('storage',()=>rows.push('after'));dispatchEvent(new Event('storage'));onstorage=()=>rows.push('replaced');dispatchEvent(new Event('storage'));onstorage={};if(onstorage!==null)throw new Error('noncallable handler');dispatchEvent(new Event('storage'));if(rows.join()!=='before,handler,after,before,replaced,after,before,after')throw new Error('storage listener order '+rows);let error;try{d.get.call({})}catch(e){error=e.name}if(error!=='TypeError')throw new Error('storage handler brand');return true})()"#,
        );
    }
    #[test]
    fn public_host_capture_with_partial_error_provider_falls_back_to_event_arguments() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        // A host without all five legacy ErrorEvent getters must not invent arguments.
        eval_value(scope, "globalThis.ErrorEvent=class HostErrorEvent extends Event {get message(){return 'host message'}}");
        crate::browser_env::capture_window_event_interfaces(scope);
        assert!(eval_value(scope, r#"(()=>{
          const event=new ErrorEvent('error',{cancelable:true});let seen;
          window.onerror=function(...args){seen=[args.length,args[0]===event,this===window];return false};
          const result=window.dispatchEvent(event);window.onerror=null;
          return JSON.stringify(seen)==='[1,true,true]'&&result===false&&event.defaultPrevented;
        })()"#).is_true());
        reset();
    }

    #[test]
    fn public_host_capture_reports_throwing_constructor_and_prototype_then_recovers() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_checked(scope);
        eval_value(scope, "globalThis.savedErrorEvent=ErrorEvent");
        for declaration in [
          "Object.defineProperty(globalThis,'ErrorEvent',{configurable:true,get(){throw new Error('host constructor failed')}})",
          "globalThis.ErrorEvent=new Proxy(savedErrorEvent,{get(target,key,receiver){if(key==='prototype')throw new Error('host prototype failed');return Reflect.get(target,key,receiver)}})",
        ] {
            eval_value(scope,declaration);
            {
                v8::tc_scope!(let catch, scope);
                crate::browser_env::capture_window_event_interfaces(catch);
                assert!(catch.has_caught(),"host interface error was lost");
                assert!(catch.exception().unwrap().to_rust_string_lossy(catch).contains("host "));
                catch.reset();
            }
            eval_value(scope,"Object.defineProperty(globalThis,'ErrorEvent',{value:savedErrorEvent,writable:true,configurable:true})");
            crate::browser_env::capture_window_event_interfaces(scope);
            assert!(eval_value(scope,r#"(()=>{let args;window.onerror=function(...values){args=values};const event=new ErrorEvent('error',{message:'restored',filename:'host.js',lineno:7,colno:9,error:42});window.dispatchEvent(event);window.onerror=null;return args.length===5&&args[0]==='restored'&&args[1]==='host.js'&&args[2]===7&&args[3]===9&&args[4]===42})()"#).is_true());
        }
        reset();
    }

    #[cfg(feature = "host-internals")]
    #[test]
    fn signal_registration_fails_closed_when_host_getter_tears_down_the_realm() {
        fn retire(scope: &mut v8::PinScope, _: v8::FunctionCallbackArguments, _: v8::ReturnValue) {
            crate::browser_env::clear_context_capabilities(scope);
        }
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        for generic in [false, true] {
            let context = v8::Context::new(scope, Default::default());
            let scope = &mut v8::ContextScope::new(scope, context);
            crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body>");
            let global = context.global(scope);
            bind_method(scope, global, "retireHostRealm", retire);
            eval_value(scope,"globalThis.getterCalls=0;globalThis.AbortSignal=class HostSignal extends EventTarget{get aborted(){getterCalls++;retireHostRealm();return false}};globalThis.target=document.createElement('div');globalThis.signal=new AbortSignal();");
            crate::browser_env::capture_window_event_interfaces(scope);
            let code = if generic {
                "globalThis.target=new EventTarget();let error;try{target.addEventListener('late',()=>{},{signal})}catch(caught){error=caught.name}error==='TypeError'&&getterCalls===1"
            } else {
                "target.addEventListener('late',()=>{},{signal});getterCalls===1"
            };
            assert!(eval_value(scope, code).is_true());
            if !generic {
                let node = v8::Local::<v8::Object>::try_from(eval_value(scope, "target")).unwrap();
                let _owner = crate::host_internals::enter_document_of(scope, node);
                let handle = crate::host_internals::handle_of(scope, node).unwrap();
                assert!(crate::host_internals::listeners_for(handle).is_empty());
            }
        }
        reset();
    }

    #[test]
    fn public_host_gc_reclaims_detached_signal_subscriptions_after_context_teardown() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        for keep_signal in [false, true] {
            let context = v8::Context::new(scope, Default::default());
            {
                v8::scope!(let setup, scope);
                let setup = &mut v8::ContextScope::new(setup, context);
                crate::browser_env::install_independent_html_checked(
                    setup,
                    "<!doctype html><body>",
                );
                // No Rust Local or connected tree retains the detached listener's node.
                eval_value(setup, "globalThis.controller=new AbortController();(()=>{const node=document.createElement('div');node.addEventListener('late',()=>{},{signal:controller.signal})})();");
                crate::browser_env::flush_ownership(setup);
                assert_eq!(
                    crate::browser_env::native_listener_subscription_count_for_testing(),
                    1
                );
                if !keep_signal {
                    eval_value(setup, "controller=null");
                }
                crate::browser_env::clear_context_capabilities(setup);
            }
            {
                let scope = &mut v8::ContextScope::new(scope, context);
                for _ in 0..3 {
                    scope.low_memory_notification();
                    crate::browser_env::flush_ownership(scope);
                }
                assert_eq!(
                    crate::browser_env::native_listener_subscription_count_for_testing(),
                    0,
                    "retired detached node kept a subscription (live signal: {keep_signal})"
                );
            }
            reset();
        }
    }
}

#[cfg(test)]
#[path = "event_listener_boundary_tests.rs"]
mod boundary_tests;
