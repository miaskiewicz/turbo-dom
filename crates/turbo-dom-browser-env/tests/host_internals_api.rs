//! Proves the `host-internals` surface is sufficient OUTSIDE the crate for
//! turbo-surf's native layout capture (live_layout_dom.rs) and compression
//! dictionary discovery (compression_dictionary_dom.rs): every exported item is
//! used here, through `turbo_dom_browser_env::host_internals::*` only.
#![cfg(feature = "host-internals")]

use std::sync::Once;
use turbo_dom_browser_env::browser_env;
use turbo_dom_browser_env::host_internals::*;

fn init_v8() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let platform = v8::new_default_platform(0, false).make_shared();
        v8::V8::initialize_platform(platform);
        v8::V8::initialize();
    });
}

#[test]
fn native_selector_preparation_projects_private_validity() {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    browser_env::install_independent_html(
        scope,
        "<!doctype html><div id=host><input id=input><div id=target></div></div>",
    );
    eval(
        scope,
        "document.getElementById('input').setCustomValidity('bad')",
    );
    let document = object(scope, "document");
    let prepared = prepare_selector(scope, document, "#host:has(input:invalid) #target").unwrap();
    let _owner = enter_document_of(scope, document);
    assert!(with_tree(|tree| {
        let target = tree.query_selector("#target").unwrap();
        tree.matches_scoped(target, prepared.match_selector(), tree.root())
    })
    .unwrap());
    let before = prepared.stamp();
    eval(
        scope,
        "document.getElementById('input').setCustomValidity('')",
    );
    assert_ne!(before, selector_state_stamp(scope, document).unwrap());
    let cleared = prepare_selector(scope, document, "#host:has(input:invalid) #target").unwrap();
    assert!(!with_tree(|tree| {
        tree.matches_scoped(
            tree.query_selector("#target").unwrap(),
            cleared.match_selector(),
            tree.root(),
        )
    })
    .unwrap());
    eval(scope, "document.getElementById('input').setCustomValidity('again'); Object.defineProperty(HTMLInputElement.prototype,'validity',{get(){throw Error('guest validity')}}); Element.prototype.matches=()=>{throw Error('guest matches')}; document.querySelectorAll=()=>{throw Error('guest query')}");
    let protected = prepare_selector(scope, document, "#host:has(input:invalid) #target").unwrap();
    assert!(with_tree(|tree| {
        tree.matches_scoped(
            tree.query_selector("#target").unwrap(),
            protected.match_selector(),
            tree.root(),
        )
    })
    .unwrap());
    browser_env::reset();
}

#[test]
fn native_selector_preparation_checks_roots_policy_and_syntax() {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    browser_env::install_independent_html(scope, "<!doctype html><div id=host></div>");
    let document = object(scope, "document");
    assert_eq!(
        prepare_selector(scope, document, "div").unwrap_err(),
        SelectorPreparationError::Unavailable
    );
    scope.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    for source in ["", "[", ":invalid(", "div:unknown"] {
        assert_eq!(
            prepare_selector(scope, document, source).unwrap_err(),
            SelectorPreparationError::InvalidSelector
        );
    }
    for source in [
        "({})",
        "document.createTextNode('text')",
        "document.createComment('x')",
        "new DOMParser().parseFromString('<div/>','text/html')",
    ] {
        let fake = object(scope, source);
        assert_eq!(
            prepare_selector(scope, fake, "div").unwrap_err(),
            SelectorPreparationError::Unavailable
        );
    }
    let unchanged = prepare_selector(scope, document, "#host").unwrap();
    assert_eq!(unchanged.match_selector(), "#host");
    for source in [
        "document.getElementById('host')",
        "document.createDocumentFragment()",
        "document.getElementById('host').attachShadow({mode:'closed'})",
    ] {
        let root = object(scope, source);
        let prepared = prepare_selector(scope, root, ":scope").unwrap();
        let _owner = enter_document_of(scope, root);
        let handle = handle_of(scope, root).unwrap();
        let expected = with_tree(|tree| tree.node_type_id(handle) == 1).unwrap();
        assert_eq!(
            with_tree(|tree| tree.matches_scoped(handle, prepared.match_selector(), handle))
                .unwrap(),
            expected
        );
    }
    retire_context(context);
    assert_eq!(
        prepare_selector(scope, document, "div").unwrap_err(),
        SelectorPreparationError::Unavailable
    );
    browser_env::reset();
}

#[test]
fn native_selector_preparation_shares_all_canonical_state_transforms() {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    browser_env::install_independent_html(scope, "<!doctype html><input id=input type=checkbox><div id=pop popover=manual></div><dialog id=dialog></dialog><div id=shadow></div>");
    eval(scope, "document.getElementById('input').checked=true;document.getElementById('pop').showPopover();document.getElementById('dialog').showModal();document.getElementById('shadow').attachShadow({mode:'open'}).innerHTML='<input required>'");
    let document = object(scope, "document");
    for source in [
        ":checked",
        ":popover-open",
        ":modal",
        ":open",
        ":interest-source",
        ":interest-target",
        ":active-view-transition",
        ":is(:checked,:popover-open,:modal,:interest-source,:active-view-transition)",
    ] {
        let authored = object(
            scope,
            &format!("Array.from(document.querySelectorAll({source:?}))"),
        );
        let authored = v8::Local::<v8::Array>::try_from(authored).unwrap();
        let mut expected = Vec::new();
        let _owner = enter_document_of(scope, document);
        for index in 0..authored.length() {
            let value = authored
                .get_index(scope, index)
                .unwrap()
                .to_object(scope)
                .unwrap();
            expected.push(handle_of(scope, value).unwrap());
        }
        let prepared = prepare_selector(scope, document, source).unwrap();
        assert_eq!(
            prepared.is_volatile(),
            source.contains("interest-") || source.contains("active-view-transition")
        );
        assert_eq!(
            with_tree(|tree| tree.query_selector_all(prepared.match_selector()).to_vec()).unwrap(),
            expected,
            "{source}"
        );
    }
    let shadow = object(scope, "document.getElementById('shadow').shadowRoot");
    let prepared = prepare_selector(scope, shadow, "input:invalid").unwrap();
    let _owner = enter_document_of(scope, shadow);
    let root = handle_of(scope, shadow).unwrap();
    assert!(with_tree(|tree| {
        let input = tree.children(root)[0];
        tree.matches_scoped(input, prepared.match_selector(), root)
    })
    .unwrap());
    browser_env::reset();
}

fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Value> {
    let code = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
}

fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
    v8::Local::<v8::Object>::try_from(eval(scope, source)).unwrap()
}

fn own<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
    name: &str,
) -> v8::Local<'s, v8::Value> {
    let key = v8::String::new(scope, name).unwrap();
    assert_eq!(
        object.has_own_property(scope, key.into()),
        Some(true),
        "{name}"
    );
    object.get(scope, key.into()).unwrap()
}

fn call<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    host: v8::Local<'s, v8::Object>,
    name: &str,
    args: &[v8::Local<'s, v8::Value>],
) -> v8::Local<'s, v8::Value> {
    let method = v8::Local::<v8::Function>::try_from(own(scope, host, name)).unwrap();
    method.call(scope, host.into(), args).unwrap()
}

/// compression_dictionary_dom.rs: composed `<link rel=compression-dictionary>`
/// discovery over the native tree, then wrapping the handles.
fn dictionary_links<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<v8::Object>,
) -> Vec<v8::Local<'s, v8::Object>> {
    let _owner: DocumentScope = enter_document_of(scope, document);
    let root: Handle = handle_of(scope, document).unwrap();
    let handles = with_tree(|tree: &Tree| {
        let mut pending = vec![root];
        let mut found = Vec::new();
        while let Some(node) = pending.pop() {
            if tree.local_name(node) == Some("link")
                && tree
                    .get_attribute(node, "rel")
                    .is_some_and(|rel| rel.eq_ignore_ascii_case("compression-dictionary"))
            {
                found.push(node);
            }
            if let Some(shadow) = tree.shadow_root(node) {
                pending.push(shadow);
            }
            pending.extend(tree.children(node).into_iter().rev());
        }
        found
    })
    .unwrap();
    handles
        .into_iter()
        .map(|handle| wrap(scope, handle))
        .collect()
}

#[test]
fn host_internals_cover_native_layout_capture_and_link_discovery() {
    init_v8();
    let isolate = &mut v8::Isolate::new(snapshot_params());
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    // A context without an independent document has nothing to enter.
    assert!(enter_context_document(context).is_none());
    browser_env::install_independent_html(
        scope,
        "<!doctype html><html><head><link rel=compression-dictionary href=/d>\
         <style id=s>p{color:red}@media screen{p{width:1px}}</style></head>\
         <body><div id=host></div><p id=p>x</p></body></html>",
    );
    eval(
        scope,
        "document.getElementById('host').attachShadow({mode:'closed'}).innerHTML=\
         '<link rel=compression-dictionary href=/shadow><slot></slot>'",
    );
    let document = object(scope, "document");

    // Document identity, browsing-context state and owner context.
    let _entered = enter_document_of(scope, document);
    let id = current_document_id();
    assert_ne!(id, 0);
    assert_eq!(document_id_of(scope, document), id);
    assert!(is_browsing_context());
    assert!(current_document_context(scope).unwrap() == context);

    // Handles <-> wrappers, with identity preserved.
    let root = handle_of(scope, document).unwrap();
    assert_eq!(with_tree(|tree| tree.node_type_id(root)), Some(9));
    let p = with_tree(|tree| tree.get_element_by_id("p"))
        .flatten()
        .unwrap();
    let js_p = object(scope, "document.getElementById('p')");
    assert!(wrap(scope, p).strict_equals(js_p.into()));
    assert_eq!(handle_of(scope, js_p), Some(p));
    assert!(with_tree(|tree| is_connected(tree, p)).unwrap());
    let plain = v8::Object::new(scope);
    assert_eq!(handle_of(scope, plain), None);

    // Composed children of a shadow host: the closed root's slot distributes the
    // host's (empty) light tree.
    let host = object(scope, "document.getElementById('host')");
    let composed = host_composed_children(scope, host).unwrap();
    assert_ne!(composed.len(), 0);
    let body = object(scope, "document.body");
    let body_children = host_composed_children(scope, body).unwrap();
    assert_eq!(body_children.len(), 2);

    // Link discovery crosses the closed shadow root.
    let links = dictionary_links(scope, document);
    assert_eq!(links.len(), 2);

    // The private CSS host: export a sheet into the JSON contract.
    let record =
        v8::Local::<v8::Object>::try_from(interface_record(scope, document).unwrap()).unwrap();
    let css_host = v8::Local::<v8::Object>::try_from(own(scope, record, "cssHost")).unwrap();
    let style = object(scope, "document.getElementById('s')");
    let sheet = call(scope, css_host, "sheet", &[style.into()]);
    assert!(!sheet.is_null_or_undefined());
    let exported = call(scope, css_host, "exportSheet", &[sheet]);
    let json = v8::json::stringify(scope, exported).unwrap();
    let json = json.to_rust_string_lossy(scope);
    let snapshot: SheetSnapshot = serde_json::from_str(&json).unwrap();
    let rule: &RuleSnapshot = &snapshot.rules[0];
    assert_eq!(
        (rule.kind, rule.css_text.as_str()),
        (1, "p { color: red; }")
    );
    assert_eq!(snapshot.rules[1].kind, 4);
    assert_eq!(snapshot.rules[1].rules.as_ref().unwrap().len(), 1);
    let adopted = call(scope, css_host, "readAdopted", &[document.into()]);
    assert_eq!(
        v8::Local::<v8::Array>::try_from(adopted).unwrap().length(),
        0
    );

    // The private image host: a loader publishes an <img>'s load state to the
    // HTMLImageElement accessors (turbo-surf#32).
    let image_host = v8::Local::<v8::Object>::try_from(own(scope, record, "imageHost")).unwrap();
    let img = object(
        scope,
        "(()=>{const img=document.createElement('img');img.src='data:,x';return img;})()",
    );
    let loaded = object(
        scope,
        "({complete:true,naturalWidth:64,naturalHeight:40,currentSrc:'https://x.test/a.png'})",
    );
    call(scope, image_host, "setState", &[img.into(), loaded.into()]);
    let key = v8::String::new(scope, "hostImage").unwrap();
    context.global(scope).set(scope, key.into(), img.into());
    let state = eval(
        scope,
        "[hostImage.complete,hostImage.naturalWidth,hostImage.naturalHeight,hostImage.currentSrc,Object.getOwnPropertyNames(hostImage).length].join()",
    );
    assert_eq!(
        state.to_rust_string_lossy(scope),
        "true,64,40,https://x.test/a.png,0"
    );
    // Its layout query: the host's layout answers a rendered image's box to the
    // width / height / x / y accessors (turbo-dom#26); null = not being rendered.
    let size = eval(scope, "[hostImage.width,hostImage.height].join()");
    assert_eq!(size.to_rust_string_lossy(scope), "64,40");
    let query = object(
        scope,
        "(img=>img===hostImage?{width:32,height:20,x:4,y:5}:null)",
    );
    call(scope, image_host, "setLayoutQuery", &[query.into()]);
    let rendered = eval(
        scope,
        "[hostImage.width,hostImage.height,hostImage.x,hostImage.y].join()",
    );
    assert_eq!(rendered.to_rust_string_lossy(scope), "32,20,4,5");
    let null = v8::null(scope);
    call(scope, image_host, "setLayoutQuery", &[null.into()]);

    // The host CSS policy and the shared zoom grammar.
    let policy: StylePolicy = cascade_policy(scope);
    assert!(policy.inline_overrides.is_empty());
    assert_eq!(zoom_value("150%"), Some(("150%".into(), 1.5)));
    assert_style_revisions(scope);
    drop(_entered);

    // Entering by context, then retiring the frame's document.
    {
        let _document = enter_context_document(context).unwrap();
        assert_eq!(current_document_id(), id);
        assert!(is_browsing_context());
    }
    retire_context(context);
    {
        let _document = enter_context_document(context).unwrap();
        assert!(!is_browsing_context());
    }
    browser_env::reset();
}

/// Isolate parameters: from the startup snapshot when `TURBO_DOM_SNAPSHOT_PATH` is set
/// (installs then take the snapshot path, turbo-dom#249).
fn snapshot_params() -> v8::CreateParams {
    match std::env::var_os("TURBO_DOM_SNAPSHOT_PATH")
        .and(turbo_dom_browser_env::browser_env::snapshot_blob())
    {
        Some(blob) => blob.create_params(),
        None => Default::default(),
    }
}

fn assert_style_revisions(scope: &mut v8::PinScope) {
    let initial = style_revisions();
    assert_eq!(style_revisions(), initial);
    eval(
        scope,
        "document.getElementById('s').sheet.insertRule('p{height:9px}',0)",
    );
    let inserted = style_revisions();
    assert!(inserted.cssom > initial.cssom);
    eval(
        scope,
        "document.getElementById('s').sheet.cssRules[0].style.height='11px'",
    );
    assert!(style_revisions().cssom > inserted.cssom);
    eval(scope, "globalThis.revisionControl=document.createElement('input');document.body.appendChild(revisionControl)");
    let before_state = style_revisions();
    eval(scope, "revisionControl.indeterminate=true");
    assert!(style_revisions().live_state > before_state.live_state);
    assert!(eval(
        scope,
        "typeof __cssomEpoch==='undefined'&&typeof __styleStateEpoch==='undefined'"
    )
    .is_true());
}

#[test]
fn cached_own_box_is_a_public_host_only_visual_rect_proof() {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::install_html(
            scope,
            "<!doctype html><style id=module>/* module */</style>",
        );
        let element = object(scope, "document.getElementById('module')");
        assert_eq!(cached_own_box(scope, element), CachedOwnBox::Unknown);
        eval(
            scope,
            "getComputedStyle(document.getElementById('module')).position",
        );
        assert_eq!(cached_own_box(scope, element), CachedOwnBox::DisplayNone);
        eval(
            scope,
            "document.getElementById('module').style.display='block'",
        );
        assert_eq!(cached_own_box(scope, element), CachedOwnBox::Unknown);
    }
    browser_env::reset();
}

#[test]
fn cached_own_box_survives_startup_snapshot_rehydration() {
    init_v8();
    let mut window =
        browser_env::install_from_snapshot("<!doctype html><style id=module>/* module */</style>")
            .unwrap();
    let (isolate, context) = window.parts();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope,isolate);
        let context = v8::Local::new(scope, context);
        let scope = &mut v8::ContextScope::new(scope, context);
        let element = object(scope, "document.getElementById('module')");
        assert_eq!(cached_own_box(scope, element), CachedOwnBox::Unknown);
        eval(
            scope,
            "getComputedStyle(document.getElementById('module')).position",
        );
        assert_eq!(cached_own_box(scope, element), CachedOwnBox::DisplayNone);
    }
    browser_env::reset();
}

fn assert_public_document_checkpoint(scope: &mut v8::PinScope) {
    let document = object(scope, "document");
    eval(scope,"globalThis.checkpointShadow=document.querySelector('main').attachShadow({mode:'closed'});checkpointShadow.innerHTML='<slot></slot><span>shadow</span>'");
    let saved: DocumentCheckpoint = document_checkpoint(scope, document).unwrap();
    let full_version = with_tree(|tree| tree.version).unwrap();
    for _ in 0..6 {
        eval(scope,"{const d=document.createElement('div');d.style.width='42px';d.appendChild(document.createElementNS('http://www.w3.org/2000/svg','svg'));}");
        assert_eq!(document_checkpoint(scope, document), Some(saved));
    }
    assert!(with_tree(|tree| tree.version).unwrap() > full_version);
    eval(
        scope,
        "document.querySelector('main').textContent='connected change'",
    );
    assert_ne!(document_checkpoint(scope, document), Some(saved));
    let saved = document_checkpoint(scope, document).unwrap();
    eval(
        scope,
        "checkpointShadow.querySelector('span').textContent='shadow mutation'",
    );
    assert_ne!(document_checkpoint(scope, document), Some(saved));
}

#[test]
fn document_checkpoint_is_public_and_survives_startup_snapshot_rehydration() {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::install_html(scope, "<!doctype html><main>connected</main>");
        assert_public_document_checkpoint(scope);
    }
    browser_env::reset();
    let mut window =
        browser_env::install_from_snapshot("<!doctype html><main>connected</main>").unwrap();
    let (isolate, context) = window.parts();
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope,isolate);
        let context = v8::Local::new(scope, context);
        let scope = &mut v8::ContextScope::new(scope, context);
        assert_public_document_checkpoint(scope);
    }
    browser_env::reset();
}

fn computed(scope: &mut v8::PinScope, id: &str, property: &str) -> String {
    eval(
        scope,
        &format!("getComputedStyle(document.getElementById('{id}')).{property}"),
    )
    .to_rust_string_lossy(scope)
}

fn matches_hover(scope: &mut v8::PinScope, id: &str) -> bool {
    eval(
        scope,
        &format!("document.getElementById('{id}').matches(':hover')"),
    )
    .boolean_value(scope)
}

#[test]
fn native_hover_chain_drives_selectors_and_cascade() {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::install_html(
            scope,
            "<!doctype html><style>#outer:hover{color:rgb(1,2,3)}#leaf:hover{color:rgb(4,5,6)}\
             #sib:hover{color:rgb(7,8,9)}</style>\
             <div id=outer><p id=leaf>leaf</p><span id=sib>sib</span></div>",
        );
        // Resting state: nothing hovers, no :hover rule applies.
        assert!(!matches_hover(scope, "outer"));
        assert_ne!(computed(scope, "outer", "color"), "rgb(1, 2, 3)");
        assert_ne!(computed(scope, "leaf", "color"), "rgb(4, 5, 6)");

        // Surf supplies the hit chain (leaf up to its ancestor); the sibling is not in it.
        let document = object(scope, "document");
        let leaf = object(scope, "document.getElementById('leaf')");
        let outer = object(scope, "document.getElementById('outer')");
        assert_eq!(
            commit_hover_chain(scope, document, &[leaf, outer]),
            Ok(true)
        );

        // Selector machinery and the cascade both see :hover consistently.
        assert!(matches_hover(scope, "leaf"));
        assert!(matches_hover(scope, "outer"));
        assert!(!matches_hover(scope, "sib"));
        assert_eq!(computed(scope, "outer", "color"), "rgb(1, 2, 3)");
        assert_eq!(computed(scope, "leaf", "color"), "rgb(4, 5, 6)");
        assert_ne!(computed(scope, "sib", "color"), "rgb(7, 8, 9)");
        assert_eq!(
            eval(scope, "document.querySelectorAll(':hover').length").int32_value(scope),
            Some(2)
        );

        // An identical commit changes nothing and avoids needless invalidation.
        let leaf2 = object(scope, "document.getElementById('leaf')");
        let outer2 = object(scope, "document.getElementById('outer')");
        assert_eq!(
            commit_hover_chain(scope, document, &[leaf2, outer2]),
            Ok(false)
        );

        // Host inspection returns the live wrappers (identity preserved).
        let chain = hover_chain(scope, document).unwrap();
        assert_eq!(chain.len(), 2);

        // Removing a hovered element makes it cease matching before the next reconcile.
        eval(scope, "document.getElementById('leaf').remove()");
        assert!(matches_hover(scope, "outer"));

        // An explicit empty chain clears the hover state.
        assert_eq!(commit_hover_chain(scope, document, &[]), Ok(true));
        assert!(!matches_hover(scope, "outer"));
        assert_ne!(computed(scope, "outer", "color"), "rgb(1, 2, 3)");
    }
    browser_env::reset();
}

#[test]
fn native_hover_chain_rejects_foreign_and_stale_nodes() {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope, isolate);
        // Two independent documents in two realms on the same isolate.
        let context_a = v8::Context::new(scope, Default::default());
        let context_b = v8::Context::new(scope, Default::default());
        {
            let scope = &mut v8::ContextScope::new(scope, context_b);
            browser_env::install_independent_html(scope, "<!doctype html><div id=other></div>");
        }
        let scope = &mut v8::ContextScope::new(scope, context_a);
        browser_env::install_independent_html(scope, "<!doctype html><div id=host></div>");
        let document = object(scope, "document");
        let host = object(scope, "document.getElementById('host')");

        // A non-node object is rejected; the chain is never partially committed.
        let fake = object(scope, "({})");
        assert_eq!(
            commit_hover_chain(scope, document, &[host, fake]),
            Err(HoverCommitError::ForeignNode)
        );
        assert!(!matches_hover(scope, "host"));

        // A node of the other document/realm is rejected (no cross-document transfer).
        let foreign = {
            let scope = &mut v8::ContextScope::new(scope, context_b);
            object(scope, "document.getElementById('other')")
        };
        assert_eq!(
            commit_hover_chain(scope, document, &[foreign]),
            Err(HoverCommitError::ForeignNode)
        );
        assert!(!matches_hover(scope, "host"));

        // The legitimate same-document commit still works after the rejections.
        let host2 = object(scope, "document.getElementById('host')");
        assert_eq!(commit_hover_chain(scope, document, &[host2]), Ok(true));
        assert!(matches_hover(scope, "host"));

        // The other document stays isolated — committing in A never hovers B's node.
        {
            let scope = &mut v8::ContextScope::new(scope, context_b);
            assert!(
                !eval(scope, "document.getElementById('other').matches(':hover')")
                    .boolean_value(scope)
            );
        }
    }
    browser_env::reset();
}

/// A minimal branded embedder `File`, captured as the realm's File host, so the drag store
/// can hold a genuine File the way turbo-surf's does.
const DRAG_FILE_HOST: &str = r#"(() => {
  const blobs = new WeakMap(), files = new WeakMap();
  class Blob { constructor(p=[],o={}){ let s=0; for(const x of p) s+=typeof x==='string'?x.length:(x.length||0); blobs.set(this,{size:s,type:String(o.type||'').toLowerCase()}); } get size(){return blobs.get(this).size;} get type(){return blobs.get(this).type;} }
  class File extends Blob { constructor(p,n,o={}){ super(p,o); files.set(this,{name:String(n)}); } get name(){return files.get(this).name;} get lastModified(){return 0;} }
  Object.defineProperty(File.prototype, Symbol.toStringTag, { value: 'File', configurable: true });
  globalThis.Blob = Blob; globalThis.File = File;
})()"#;

/// The published host-internals drag surface, driven end to end from OUTSIDE the crate the way
/// turbo-surf's native drag will: create a document-owned operation, associate a genuine
/// branded DataTransfer per dispatch, enforce the stage access modes and the quota/effect
/// verdict, and release it on disposal.
#[test]
fn host_drag_operation_surface_drives_a_native_drag() {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
    {
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::install_html(scope, "<!doctype html><body>");
        eval(scope, "globalThis.__tasks=[];globalThis.setTimeout=cb=>{__tasks.push(cb);return __tasks.length}");
        browser_env::capture_popover_scheduler(scope);
        eval(scope, DRAG_FILE_HOST);
        browser_env::capture_file_host(scope);

        let document = object(scope, "document");
        let _entered = enter_document_of(scope, document);

        let id = create_drag_operation(
            &[("text/plain".to_string(), "seed".to_string())],
            DragLimits::default(),
        )
        .unwrap();

        // dragstart: read/write. The wrapper is a genuine branded DataTransfer the embedder can
        // attach to a DragEvent in this realm.
        set_drag_access(id, DragAccess::ReadWrite).unwrap();
        let wrapper = associate_drag_event(scope, id).unwrap();
        let key = v8::String::new(scope, "dt").unwrap();
        context.global(scope).set(scope, key.into(), wrapper.into());
        assert!(eval(scope, "dt instanceof DataTransfer").boolean_value(scope));
        assert!(eval(
            scope,
            "new DragEvent('dragstart',{dataTransfer:dt}).dataTransfer===dt"
        )
        .boolean_value(scope));
        eval(scope, "dt.setData('text/plain','hello'); dt.items.add(new File(['abcd'],'a.png',{type:'image/png'}))");
        set_drag_effect_allowed(id, "copyMove").unwrap();
        set_drag_drop_effect(id, "copy").unwrap();

        let verdict = drag_verdict(id).unwrap();
        assert_eq!(verdict.item_count, 2);
        assert!(!verdict.failed);
        assert_eq!(verdict.selected_effect, DropEffect::Copy);

        // drop: read-only payload; a write is silently refused.
        disassociate_drag_event(id).unwrap();
        set_drag_access(id, DragAccess::ReadOnly).unwrap();
        let drop_wrapper = associate_drag_event(scope, id).unwrap();
        context
            .global(scope)
            .set(scope, key.into(), drop_wrapper.into());
        assert_eq!(
            eval(scope, "dt.getData('text/plain')").to_rust_string_lossy(scope),
            "hello"
        );
        eval(scope, "dt.setData('text/plain','blocked')");
        assert_eq!(
            eval(scope, "dt.getData('text/plain')").to_rust_string_lossy(scope),
            "hello"
        );

        assert_eq!(dispose_drag_operation(id), DisposeOutcome::Released);
        assert_eq!(
            drag_verdict(id).unwrap_err(),
            DragOperationError::UnknownOperation
        );
    }
    browser_env::reset();
}

#[path = "host_internals_api/storage_collection.rs"]
mod storage_collection;
