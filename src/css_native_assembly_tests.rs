use super::*;
use crate::css_resolve::retained::assembly::ASSEMBLED_TARGETS;
fn assembly_fixture() -> (PreparedHandle, Value, Value, Value) {
    let mut input = request(2, false);
    input["selectorAnswers"] = json!([]);
    input["contextRoots"] = json!([{"treeScope":1,"root":1,"host":null,"parentTreeScope":null}]);
    input["limits"]["routingContexts"] = json!(8);
    let mut rows = Vec::new();
    let mut nodes = Vec::new();
    for id in 2..=4 {
        let mut row = target(id);
        row["subjectId"] = json!(id);
        row["treeScope"] = json!(1);
        row["parentId"] = if id == 2 { Value::Null } else { json!(id - 1) };
        row["path"] = json!((1..=id).rev().collect::<Vec<_>>());
        row["context"]["isRoot"] = json!(id == 2);
        row["inline"] = json!(if id == 2 {
            "color:red;--tone:blue"
        } else {
            "color:var(--tone)"
        }
        .encode_utf16()
        .collect::<Vec<_>>());
        nodes.push(json!({"id":id,"parent":id-1,"inline":row["inline"]}));
        rows.push(row);
    }
    input["targets"] = json!(rows);
    let graph = json!({"abiVersion":1,"documentId":1,"nodes":nodes});
    let compact = json!({"abiVersion":1,"targetId":4,"context":target(4)["context"],"limits":input["limits"]});
    (prepared(&compiled("")), input, graph, compact)
}
fn matching(input: &Value) -> Value {
    json!({"contextRoots":input["contextRoots"],"domains":input["domains"],"selectorAnswers":input["selectorAnswers"],"scopeAnswers":input["scopeAnswers"]})
}
#[test]
fn native_assembly_preserves_chain_contexts_values_and_exact_success_cache() {
    let (mut owner, input, graph, compact) = assembly_fixture();
    let expected = owner.resolve_batch(&input.to_string()).unwrap();
    let token = owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    ASSEMBLED_TARGETS.with(|count| count.set(0));
    assert_eq!(
        owner
            .resolve_assembled(&compact.to_string(), &token)
            .unwrap(),
        expected
    );
    assert_eq!(
        owner
            .resolve_assembled(&compact.to_string(), &token)
            .unwrap(),
        expected
    );
    ASSEMBLED_TARGETS.with(|count| assert_eq!(count.get(), 3));
    assert_eq!(owner.matching.as_ref().unwrap().cascade_calls(), 1);
    let mut changed = compact.clone();
    changed["context"]["initialFontSize"] = json!("20px");
    let mut changed_input = input.clone();
    for target in changed_input["targets"].as_array_mut().unwrap() {
        target["context"]["initialFontSize"] = json!("20px");
    }
    assert_eq!(
        owner
            .resolve_assembled(&changed.to_string(), &token)
            .unwrap(),
        owner.resolve_batch(&changed_input.to_string()).unwrap()
    );
}
#[test]
fn native_assembly_original_budget_failures_survive_warm_hits() {
    let (mut owner, input, graph, compact) = assembly_fixture();
    let token = owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    owner
        .resolve_assembled(&compact.to_string(), &token)
        .unwrap();
    for key in [
        "targets",
        "pathNodes",
        "inputUnits",
        "retainedResultUnits",
        "routingContexts",
        "inlineDeclarations",
        "inlineProperties",
    ] {
        let mut small = compact.clone();
        small["limits"][key] = json!(0);
        let mut full = input.clone();
        full["limits"][key] = json!(0);
        assert_eq!(
            owner
                .resolve_assembled(&small.to_string(), &token)
                .unwrap_err(),
            owner.resolve_batch(&full.to_string()).unwrap_err(),
            "{key}"
        );
    }
}
#[test]
fn native_assembly_graph_validation_is_atomic_and_owner_scoped() {
    let (mut owner, input, graph, compact) = assembly_fixture();
    let facts = matching(&input).to_string();
    let limits = input["limits"].to_string();
    let token = owner
        .store_assembly_matching(&facts, &limits, &graph.to_string())
        .unwrap()
        .unwrap();
    let expected = owner
        .resolve_assembled(&compact.to_string(), &token)
        .unwrap();
    for parent in [4, 99] {
        let mut bad = graph.clone();
        bad["nodes"][0]["parent"] = json!(parent);
        assert!(owner
            .store_assembly_matching(&facts, &limits, &bad.to_string())
            .is_err());
        assert_eq!(
            owner
                .resolve_assembled(&compact.to_string(), &token)
                .unwrap(),
            expected
        );
    }
    assert!(owner
        .store_assembly_matching(&facts, &limits, &" ".repeat(262_145))
        .unwrap()
        .is_none());
    assert_eq!(
        owner
            .resolve_assembled(&compact.to_string(), &token)
            .unwrap(),
        expected
    );
    let (other, _, _, _) = assembly_fixture();
    assert!(other
        .resolve_assembled("bad", &token)
        .unwrap_err()
        .contains("StaleMatching"));
    let replacement = owner.store_matching(&facts, &limits).unwrap();
    assert!(owner
        .resolve_assembled("bad", &token)
        .unwrap_err()
        .contains("StaleMatching"));
    assert!(owner
        .resolve_assembled("bad", &replacement)
        .unwrap_err()
        .contains("AssemblyUnavailable"));
    owner.dispose();
    assert!(owner
        .resolve_assembled("bad", &replacement)
        .unwrap_err()
        .contains("Disposed"));
}

#[test]
fn failed_assembly_keeps_existing_native_state_mode_and_receipt() {
    let (mut owner, input, graph, compact) = assembly_fixture();
    let token = owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    let full =
        json!({"abiVersion":1,"targets":input["targets"],"limits":input["limits"]}).to_string();
    let slot = owner.matching.as_ref().unwrap();
    let original = slot.resolve_state(owner.model().unwrap(), &full).unwrap();
    let before = owner.retained_bytes();
    let mut small = compact.clone();
    small["limits"]["inputUnits"] = json!(0);
    let mut invalid = compact.clone();
    invalid["limits"]["computation"]["maxTotalUnits"] = json!(0);
    for bad in ["bad".to_owned(), small.to_string(), invalid.to_string()] {
        assert!(owner.resolve_assembled(&bad, &token).is_err());
        assert_eq!(owner.retained_bytes(), before);
        let after = slot.resolve_state(owner.model().unwrap(), &full).unwrap();
        assert!(std::sync::Arc::ptr_eq(&original, &after));
    }
}

fn assembly_projection() -> Value {
    json!({"abiVersion":1,"targetId":4,"textDecoration":"declared","includeUsedProperties":true,
        "limits":{"targets":8,"inputUnits":8192,"retainedUnits":16384,"computation":computation()}})
}
fn assembly_owner() -> (PreparedHandle, String, String, String) {
    let (mut owner, input, graph, compact) = assembly_fixture();
    let token = owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    let full =
        json!({"abiVersion":1,"targets":input["targets"],"limits":input["limits"]}).to_string();
    (owner, token, full, compact.to_string())
}
#[test]
fn assembled_native_state_matches_original_projection_without_transport_rows() {
    let (owner, token, full, compact) = assembly_owner();
    let projection = assembly_projection().to_string();
    let expected = owner
        .resolve_style_state(&full, &token, &projection)
        .unwrap();
    crate::css_resolve::take_transport_work();
    let actual = owner
        .resolve_assembled_style_state(&compact, &token, &projection)
        .unwrap();
    assert_eq!(actual, expected);
    assert_eq!(crate::css_resolve::take_transport_work(), (0, 0));
    let slot = owner.matching.as_ref().unwrap();
    let count = slot.cascade_calls();
    assert_eq!(
        owner
            .resolve_assembled_style_state(&compact, &token, &projection)
            .unwrap(),
        expected
    );
    assert_eq!(slot.cascade_calls(), count);
    assert!(slot.payload_bytes() <= 256 * 1024);
    for id in [2, 3, 4] {
        let mut selected = assembly_projection();
        selected["targetId"] = json!(id);
        assert_eq!(
            owner
                .resolve_assembled_style_state(&compact, &token, &selected.to_string())
                .unwrap(),
            owner
                .resolve_style_state(&full, &token, &selected.to_string())
                .unwrap()
        );
    }
}
#[test]
fn assembled_state_and_full_state_never_accept_each_others_request_namespace() {
    let (owner, token, full, compact) = assembly_owner();
    let projection = assembly_projection().to_string();
    owner
        .resolve_assembled_style_state(&compact, &token, &projection)
        .unwrap();
    let before = owner.retained_bytes();
    assert!(owner
        .resolve_style_state(&compact, &token, &projection)
        .unwrap_err()
        .contains("CSSBackendTransport"));
    assert_eq!(owner.retained_bytes(), before);
    owner
        .resolve_style_state(&full, &token, &projection)
        .unwrap();
    let before = owner.retained_bytes();
    assert!(owner
        .resolve_assembled_style_state(&full, &token, &projection)
        .unwrap_err()
        .contains("CSSBackendTransport"));
    assert_eq!(owner.retained_bytes(), before);
}
#[test]
fn assembled_state_failures_keep_original_mode_and_projection_limits_are_fresh() {
    let (owner, token, full, compact) = assembly_owner();
    let original = owner.resolve_matching(&full, &token).unwrap();
    let before = owner.retained_bytes();
    let projection = assembly_projection().to_string();
    assert!(owner
        .resolve_assembled_style_state("bad", &token, &projection)
        .is_err());
    assert_eq!(owner.retained_bytes(), before);
    assert_eq!(owner.resolve_matching(&full, &token).unwrap(), original);
    // A successful cascade may publish state before an invalid projection,
    // exactly as the accepted full-request native-state API does.
    assert!(owner
        .resolve_assembled_style_state(&compact, &token, "bad")
        .is_err());
    let slot = owner.matching.as_ref().unwrap();
    let state = slot
        .resolve_assembled_state(owner.model().unwrap(), &compact)
        .unwrap();
    let good = owner
        .resolve_assembled_style_state(&compact, &token, &projection)
        .unwrap();
    for key in ["targets", "inputUnits", "retainedUnits"] {
        let mut short = assembly_projection();
        short["limits"][key] = json!(0);
        assert!(owner
            .resolve_assembled_style_state(&compact, &token, &short.to_string())
            .is_err());
        assert_eq!(
            owner
                .resolve_assembled_style_state(&compact, &token, &projection)
                .unwrap(),
            good
        );
        let current = slot
            .resolve_assembled_state(owner.model().unwrap(), &compact)
            .unwrap();
        assert!(std::sync::Arc::ptr_eq(&state, &current));
    }
    let mut bad: Value = serde_json::from_str(&compact).unwrap();
    bad["limits"]["pathNodes"] = json!(0);
    let before = owner.retained_bytes();
    assert!(owner
        .resolve_assembled_style_state(&bad.to_string(), &token, &projection)
        .is_err());
    assert_eq!(owner.retained_bytes(), before);
    assert!(owner
        .resolve_assembled_style_state("bad", "foreign", "bad")
        .unwrap_err()
        .contains("StaleMatching"));
}
#[test]
fn assembled_state_graph_replacement_retires_old_owner_token() {
    let (mut owner, token, _, compact) = assembly_owner();
    let projection = assembly_projection().to_string();
    owner
        .resolve_assembled_style_state(&compact, &token, &projection)
        .unwrap();
    let (_, input, mut graph, _) = assembly_fixture();
    graph["nodes"][2]["inline"] = json!("color:green".encode_utf16().collect::<Vec<_>>());
    let replacement = owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    assert!(owner
        .resolve_assembled_style_state("bad", &token, "bad")
        .unwrap_err()
        .contains("StaleMatching"));
    let value: Value = serde_json::from_str(
        &owner
            .resolve_assembled_style_state(&compact, &replacement, &projection)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        value["targets"][0]["values"]["color"],
        json!("rgb(0, 128, 0)".encode_utf16().collect::<Vec<_>>())
    );
    owner.dispose();
    assert!(owner
        .resolve_assembled_style_state("bad", &replacement, "bad")
        .unwrap_err()
        .contains("Disposed"));
}

#[test]
fn assembly_admission_guards_leave_previous_success_usable() {
    let (mut owner, input, graph, compact) = assembly_fixture();
    let facts = matching(&input).to_string();
    let limits = input["limits"].to_string();
    let token = owner
        .store_assembly_matching(&facts, &limits, &graph.to_string())
        .unwrap()
        .unwrap();
    let expected = owner
        .resolve_assembled(&compact.to_string(), &token)
        .unwrap();
    for (pointer, value, error) in [
        ("/abiVersion", json!(2), "AbiVersion"),
        ("/documentId", json!(99), "AssemblyContext"),
        ("/nodes/1/id", json!(2), "DuplicateTarget"),
        ("/nodes/1/id", json!(1), "DuplicateTarget"),
    ] {
        let mut bad = graph.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        assert!(owner
            .store_assembly_matching(&facts, &limits, &bad.to_string())
            .unwrap_err()
            .contains(error));
        assert_eq!(
            owner
                .resolve_assembled(&compact.to_string(), &token)
                .unwrap(),
            expected
        );
    }
    for (pointer, value, error) in [
        ("/abiVersion", json!(2), "AbiVersion"),
        ("/context/isRoot", json!(true), "AssemblyContext"),
        ("/targetId", json!(99), "MissingTarget"),
    ] {
        let mut bad = compact.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        assert!(owner
            .resolve_assembled(&bad.to_string(), &token)
            .unwrap_err()
            .contains(error));
        assert!(owner
            .resolve_assembled_style_state(
                &bad.to_string(),
                &token,
                &assembly_projection().to_string()
            )
            .unwrap_err()
            .contains(error));
        assert_eq!(
            owner
                .resolve_assembled(&compact.to_string(), &token)
                .unwrap(),
            expected
        );
    }
    let mut empty = matching(&input);
    empty["contextRoots"] = json!([]);
    assert!(owner
        .store_assembly_matching(&empty.to_string(), &limits, &graph.to_string())
        .unwrap_err()
        .contains("AssemblyContext"));
    assert_eq!(
        owner
            .resolve_assembled(&compact.to_string(), &token)
            .unwrap(),
        expected
    );
}

#[test]
fn decoded_graph_and_matching_share_retention_cap_atomically() {
    let (mut owner, input, graph, compact) = assembly_fixture();
    let token = owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    let expected = owner
        .resolve_assembled(&compact.to_string(), &token)
        .unwrap();
    let mut facts = matching(&input);
    facts["domains"] = json!([{"id":0,"nodeIds":(2..20_002).collect::<Vec<_>>()}]);
    facts["selectorAnswers"] =
        json!([{"selectorId":0,"itemId":0,"rootId":null,"domainId":0,"matches":[2]}]);
    let mut limits = input["limits"].clone();
    limits["answerIds"] = json!(30_000);
    let large = json!({"abiVersion":1,"documentId":1,"nodes":(2..6002).map(|id|json!({"id":id,"parent":1,"inline":null})).collect::<Vec<_>>()}).to_string();
    assert!(large.len() < 256 * 1024);
    assert!(facts.to_string().len() < 256 * 1024);
    assert!(owner
        .store_assembly_matching(&facts.to_string(), &limits.to_string(), &large)
        .unwrap()
        .is_none());
    assert_eq!(
        owner
            .resolve_assembled(&compact.to_string(), &token)
            .unwrap(),
        expected
    );
}

#[test]
fn media_facts_round_trip_without_changing_numeric_or_boolean_values() {
    for value in [
        json!({"kind":"number","value":3.5}),
        json!({"kind":"lengthPx","value":42.0}),
        json!({"kind":"ratio","value":[16.0,9.0]}),
        json!({"kind":"resolutionDppx","value":2.0}),
        json!({"kind":"ident","value":"dark"}),
        json!({"kind":"boolean","value":false}),
    ] {
        let original: MediaFact = serde_json::from_value(value.clone()).unwrap();
        let round_trip = MediaFact::from(FeatureValue::from(original));
        assert_eq!(serde_json::to_value(round_trip).unwrap(), value);
    }
    assert_eq!(CascadeOrigin::from(Origin::User), CascadeOrigin::User);
}

#[test]
fn selector_metadata_preserves_invalid_and_generated_policy_rows() {
    use turbo_dom_core::rtdom::computed_css::selector_policy::{
        GeneratedPseudo, SelectorPolicy, SelectorPolicyInspection, SelectorTarget,
    };
    use turbo_dom_core::rtdom::query::{SelectorError, SubjectSeed};
    assert_eq!(
        subject_seed(Some(SubjectSeed::Id("target"))),
        json!({"kind":"id","valueUnits":"target".encode_utf16().collect::<Vec<_>>()})
    );
    assert_eq!(
        selector_policy_metadata(&SelectorPolicyInspection::Invalid),
        json!({"invalid":true})
    );
    for (pseudo, name) in [
        (GeneratedPseudo::Before, "before"),
        (GeneratedPseudo::After, "after"),
    ] {
        let policy = SelectorPolicyInspection::Items(vec![SelectorPolicy {
            index: 0,
            host_reference: false,
            target: SelectorTarget::Generated { pseudo },
            specificity: Some((0, 0, 1)),
        }]);
        assert_eq!(
            selector_policy_metadata(&policy)[0]["target"],
            json!({"kind":"generated","pseudo":name})
        );
    }
    let invalid: Result<turbo_dom_core::rtdom::query::SelectorList, SelectorError> =
        turbo_dom_core::rtdom::query::parse_for_cascade("[");
    assert!(invalid.is_err());
    assert_eq!(selector_items(&invalid, false), Value::Null);
}

#[test]
fn final_assembly_target_moves_context_without_an_extra_clone() {
    use crate::css_resolve::retained::assembly::CLONED_CONTEXTS;
    let (mut owner, input, graph, compact) = assembly_fixture();
    let token = owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    for id in [2, 3, 4] {
        let mut request = compact.clone();
        request["targetId"] = json!(id);
        let mut full = input.clone();
        full["targets"]
            .as_array_mut()
            .unwrap()
            .truncate(id as usize - 1);
        CLONED_CONTEXTS.with(|count| count.set(0));
        ASSEMBLED_TARGETS.with(|count| count.set(0));
        let actual = owner
            .resolve_assembled(&request.to_string(), &token)
            .unwrap();
        assert_eq!(actual, owner.resolve_batch(&full.to_string()).unwrap());
        assert_eq!(CLONED_CONTEXTS.with(std::cell::Cell::get), id as usize - 2);
        assert_eq!(
            ASSEMBLED_TARGETS.with(std::cell::Cell::get),
            id as usize - 1
        );
        assert_eq!(
            owner
                .resolve_assembled(&request.to_string(), &token)
                .unwrap(),
            actual
        );
        assert_eq!(CLONED_CONTEXTS.with(std::cell::Cell::get), id as usize - 2);
    }
}

include!("css_assembly_prefix_tests.rs");

#[test]
fn native_assembly_stops_expansion_at_first_budget_failure() {
    use crate::css_resolve::retained::assembly::{CLONED_CONTEXTS, COPIED_PATH_UNITS};
    let (mut owner, input, _, mut compact) = assembly_fixture();
    let count = 1024_u32;
    let graph = json!({"abiVersion":1,"documentId":1,"nodes":(2..count+2)
        .map(|id|json!({"id":id,"parent":id-1,"inline":null})).collect::<Vec<_>>()});
    let token = owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    compact["targetId"] = json!(count + 1);
    compact["limits"]["targets"] = json!(count);
    for key in ["pathNodes", "inputUnits"] {
        let mut bad = compact.clone();
        bad["limits"][key] = json!(0);
        CLONED_CONTEXTS.with(|count| count.set(0));
        COPIED_PATH_UNITS.with(|count| count.set(0));
        assert!(owner
            .resolve_assembled(&bad.to_string(), &token)
            .unwrap_err()
            .contains("ResourceLimit"));
        assert_eq!(CLONED_CONTEXTS.with(std::cell::Cell::get), 1, "{key}");
        assert_eq!(COPIED_PATH_UNITS.with(std::cell::Cell::get), 2, "{key}");
    }
}

#[test]
fn native_assembly_cutoff_preserves_full_request_first_errors() {
    let (mut owner, input, graph, compact) = assembly_fixture();
    let token = owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    let projection = assembly_projection().to_string();
    let mut errors = std::collections::BTreeSet::new();
    for (pointer, value) in [
        ("/context/initialColor", json!("invalid(")),
        ("/context/initialFontSize", json!("invalid(")),
        ("/context/initialFontFamily", json!("👩‍🔬")),
        ("/limits/computation/maxTotalUnits", json!(0)),
        ("/limits/routingContexts", json!(0)),
        ("/limits/inlineDeclarations", json!(0)),
        ("/limits/inputUnits", json!(40)),
        ("/limits/inputUnits", json!(usize::MAX)),
    ] {
        for path_nodes in [0, 1, 2, 4, 5, 9, usize::MAX] {
            let mut short = compact.clone();
            *short.pointer_mut(pointer).unwrap() = value.clone();
            short["limits"]["pathNodes"] = json!(path_nodes);
            let mut full = input.clone();
            full["limits"] = short["limits"].clone();
            for row in full["targets"].as_array_mut().unwrap() {
                let root = row["context"]["isRoot"].clone();
                row["context"] = short["context"].clone();
                row["context"]["isRoot"] = root;
            }
            let full_wire =
                json!({"abiVersion":1,"targets":full["targets"],"limits":full["limits"]})
                    .to_string();
            let expected = owner.resolve_batch(&full.to_string());
            if let Err(error) = &expected {
                errors.insert(error.clone());
            }
            assert_eq!(
                owner.resolve_assembled(&short.to_string(), &token),
                expected,
                "{pointer}={value}, path={path_nodes}"
            );
            assert_eq!(
                owner.resolve_assembled_style_state(&short.to_string(), &token, &projection),
                owner.resolve_style_state(&full_wire, &token, &projection),
                "state {pointer}={value}, path={path_nodes}"
            );
        }
    }
    assert!(errors.iter().any(|error| error.contains("ResourceLimit")));
    assert!(
        errors.iter().any(|error| !error.contains("ResourceLimit")),
        "{errors:?}"
    );
}

#[test]
fn native_assembly_graph_validation_reads_each_parent_once() {
    use crate::css_resolve::retained::assembly::PARENT_READS;
    for forward in [false, true] {
        let (mut owner, input, _, _) = assembly_fixture();
        let count = 1024_u32;
        let nodes = (2..count + 2)
            .map(|id| {
                let parent = if forward {
                    if id == count + 1 {
                        1
                    } else {
                        id + 1
                    }
                } else {
                    id - 1
                };
                json!({"id":id,"parent":parent,"inline":null})
            })
            .collect::<Vec<_>>();
        let graph = json!({"abiVersion":1,"documentId":1,"nodes":nodes});
        PARENT_READS.with(|reads| reads.set(0));
        let token = owner
            .store_assembly_matching(
                &matching(&input).to_string(),
                &input["limits"].to_string(),
                &graph.to_string(),
            )
            .unwrap();
        assert!(token.is_some());
        assert_eq!(
            PARENT_READS.with(std::cell::Cell::get),
            count as usize,
            "forward={forward}"
        );
    }
}

#[test]
fn native_assembly_graph_validation_keeps_first_path_error_and_atomic_token() {
    let (mut owner, input, graph, compact) = assembly_fixture();
    let facts = matching(&input).to_string();
    let limits = input["limits"].to_string();
    let token = owner
        .store_assembly_matching(&facts, &limits, &graph.to_string())
        .unwrap()
        .unwrap();
    let expected = owner
        .resolve_assembled(&compact.to_string(), &token)
        .unwrap();
    for (parents, error) in [
        ([2, 99, 1], "InvalidPath"),
        ([99, 3, 1], "MissingParent"),
        ([3, 2, 99], "InvalidPath"),
        ([3, 1, 99], "MissingParent"),
    ] {
        let nodes = parents
            .iter()
            .enumerate()
            .map(|(index, parent)| json!({"id":index + 2,"parent":parent,"inline":null}))
            .collect::<Vec<_>>();
        let bad = json!({"abiVersion":1,"documentId":1,"nodes":nodes});
        assert!(owner
            .store_assembly_matching(&facts, &limits, &bad.to_string())
            .unwrap_err()
            .contains(error));
        assert_eq!(
            owner
                .resolve_assembled(&compact.to_string(), &token)
                .unwrap(),
            expected
        );
    }
}

#[test]
fn native_assembly_graph_validation_matches_original_path_order_exhaustively() {
    fn original_error(parents: &[u32; 3]) -> Option<&'static str> {
        for start in 2..=4 {
            let mut id = start;
            let mut visited = std::collections::BTreeSet::new();
            while id != 1 {
                if !visited.insert(id) {
                    return Some("InvalidPath");
                }
                if !(2..=4).contains(&id) {
                    return Some("MissingParent");
                }
                id = parents[id as usize - 2];
            }
        }
        None
    }
    let (mut owner, input, _, _) = assembly_fixture();
    let facts = matching(&input).to_string();
    let limits = input["limits"].to_string();
    for first in [1, 2, 3, 4, 99] {
        for second in [1, 2, 3, 4, 99] {
            for third in [1, 2, 3, 4, 99] {
                let parents = [first, second, third];
                let nodes = [4, 2, 3]
                    .map(|id| json!({"id":id,"parent":parents[id as usize - 2],"inline":null}));
                let graph = json!({"abiVersion":1,"documentId":1,"nodes":nodes});
                let result = owner.store_assembly_matching(&facts, &limits, &graph.to_string());
                match original_error(&parents) {
                    Some(error) => assert!(result.unwrap_err().contains(error), "{parents:?}"),
                    None => assert!(result.unwrap().is_some(), "{parents:?}"),
                }
            }
        }
    }
}
