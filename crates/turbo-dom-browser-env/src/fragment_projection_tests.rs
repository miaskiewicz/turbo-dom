use super::*;

fn fixture(f: impl FnOnce(&mut v8::PinScope, &mut Parser, Handle, Handle, Handle)) {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_independent_html_checked(
        scope,
        "<!doctype html><body><div id=p><i id=n></i><b id=ref></b></div></body>",
    );
    v8::tc_scope!(let scope, scope);
    let id = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .unwrap()
        .0;
    let owner = DomScope::enter(id);
    let (parent, node, anchor) = with_tree(|tree| {
        (
            tree.query_selector("#p").unwrap(),
            tree.query_selector("#n").unwrap(),
            tree.query_selector("#ref").unwrap(),
        )
    })
    .unwrap();
    let stream =
        with_tree_mut(|tree| DocumentStream::new_fragment(tree, parent, parent, None, None))
            .unwrap()
            .unwrap();
    let mut state = Parser {
        stream,
        owner: DOM_ID.with(|id| id.get()),
        context: parent,
        target: parent,
        wrappers: FxHashMap::default(),
    };
    for raw in [parent, node, anchor] {
        state.object(scope, raw);
    }
    crate::browser_env::run_js_checked(scope,"globalThis.p=document.getElementById('p');globalThis.n=document.getElementById('n');globalThis.ref=document.getElementById('ref');const frame=document.createElement('iframe');document.body.append(frame);frame.contentDocument.body.append(p);");
    f(scope, &mut state, parent, node, anchor);
    drop(owner);
    reset();
}
#[test]
fn projection_reference_tracks_guest_moves_and_detached_removal_is_a_noop() {
    fixture(|scope, state, parent, node, anchor| {
        let parent_object = state.object(scope, parent);
        assert!(reference(scope, state, parent_object, Some(anchor)).is_some());
        crate::browser_env::run_js_checked(scope, "document.body.append(ref);n.remove();");
        assert!(reference(scope, state, parent_object, Some(anchor)).is_none());
        replay(scope, state, &[], vec![FragmentMutation::Remove { node }]);
        let object = state.object(scope, node);
        let _owner = DomScope::for_object(scope, object);
        assert_eq!(
            with_tree(|tree| tree.parent(handle_of(scope, object).unwrap())),
            Some(None)
        );
    });
}
#[test]
fn projection_cycle_reports_a_dom_error() {
    fixture(|scope, state, parent, node, _| {
        crate::browser_env::run_js_checked(scope, "n.remove();n.append(p);");
        v8::tc_scope!(let scope, scope);
        replay(
            scope,
            state,
            &[],
            vec![FragmentMutation::Insert {
                parent,
                before: None,
                node,
            }],
        );
        assert!(scope.has_caught());
        let exception = scope.exception().unwrap();
        assert!(exception
            .to_rust_string_lossy(scope)
            .starts_with("HierarchyRequestError"));
    });
}
#[test]
fn projection_template_batch_does_not_repeat_already_adopted_moves() {
    fixture(|scope, state, _, _, _| {
        // A parser batch may insert, remove and reinsert a node before publishing.
        let (template, content, child) = with_tree_mut(|tree| {
            let host = tree.create_element("div");
            tree.set_inner_html(host, "<template><b></b></template>");
            let template = tree.first_child(host).unwrap();
            let content = tree.first_child(template).unwrap();
            let child = tree.first_child(content).unwrap();
            (template, content, child)
        })
        .unwrap();
        replay(
            scope,
            state,
            &[template, content, child],
            vec![
                FragmentMutation::Template { template, content },
                FragmentMutation::Remove { node: child },
                FragmentMutation::Insert {
                    parent: content,
                    before: None,
                    node: child,
                },
            ],
        );
        let object = state.object(scope, content);
        let _owner = DomScope::for_object(scope, object);
        assert_eq!(
            with_tree(|tree| tree.children(handle_of(scope, object).unwrap()).len()),
            Some(1)
        );
    });
}
