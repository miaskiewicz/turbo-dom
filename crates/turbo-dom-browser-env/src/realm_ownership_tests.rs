use super::*;

#[test]
fn collected_graph_members_release_sparse_storage() {
    crate::browser_env::tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let document = v8::Object::new(scope);
    let mut graph = DocumentGraph::new(scope, document).unwrap();
    {
        v8::scope!(let inner, scope);
        // A batch can observe wrappers before the next component reconcile.
        for id in 1..=2048 {
            let wrapper = v8::Object::new(inner);
            graph
                .observe_component(inner, id, wrapper, id, false)
                .unwrap();
            graph.observe(inner, id, wrapper, false).unwrap();
        }
    }
    scope.low_memory_notification();
    graph.sweep();
    graph
        .reconcile_components(scope, |_| panic!("collected member reached root walk"))
        .unwrap();
    assert!(graph.wrappers.is_empty());
    assert!(graph.components.is_empty());
    assert!(graph.fresh.is_empty());
    assert!(graph.placed.is_empty());
    assert!(graph.wrappers.capacity() <= 64);
    assert!(graph.components.capacity() <= 64);
    assert!(graph.fresh.capacity() <= 64);
    assert!(graph.placed.capacity() <= 64);
}
