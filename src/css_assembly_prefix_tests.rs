fn prefix_state(
    owner: &PreparedHandle,
    wire: &str,
) -> std::sync::Arc<crate::css_resolve::native_state::NativeStyleState> {
    owner
        .matching
        .as_ref()
        .unwrap()
        .resolve_assembled_state(owner.model().unwrap(), wire)
        .unwrap()
}
#[test]
fn complete_prefix_skips_only_core_and_rechecks_routes_and_defaults() {
    use crate::css_resolve::prefix::take_work;
    let (owner, _, full, compact) = assembly_owner();
    take_work();
    let long = prefix_state(&owner, &compact);
    assert_eq!(take_work(), [3, 0, 3, 3]);
    let mut request: Value = serde_json::from_str(&compact).unwrap();
    request["targetId"] = json!(3);
    let short = prefix_state(&owner, &request.to_string());
    assert_eq!(take_work(), [0, 2, 2, 2]);
    assert_eq!(short.order(), &[2, 3]);
    crate::css_resolve::native_state::take_membership_checks();
    short.rows();
    assert_eq!(
        crate::css_resolve::native_state::take_membership_checks(),
        0
    );
    assert!(short.style(4).is_none());
    assert_eq!(
        crate::css_resolve::native_state::take_membership_checks(),
        2
    );
    assert!(short.renderer(4).is_none());
    assert!(short.extras(4).is_none());
    assert!(short.prefix(vec![2, 3, 4].into_boxed_slice()).is_none());
    let mut projection = assembly_projection();
    projection["limits"]["targets"] = json!(0);
    let error = crate::css_serialize::project_state(&short, &projection.to_string()).unwrap_err();
    assert!(error.contains("StyleStateTargetMissing"));
    projection = assembly_projection();
    projection["targetId"] = json!(3);
    let mut full: Value = serde_json::from_str(&full).unwrap();
    full["targets"].as_array_mut().unwrap().truncate(2);
    let expected = owner
        .matching
        .as_ref()
        .unwrap()
        .resolve_state(owner.model().unwrap(), &full.to_string())
        .unwrap();
    assert_eq!(
        short.legacy_wire().unwrap(),
        expected.legacy_wire().unwrap()
    );
    assert_eq!(
        crate::css_serialize::project_state(&short, &projection.to_string()).unwrap(),
        crate::css_serialize::project_state(&expected, &projection.to_string()).unwrap()
    );
    take_work();
    request["targetId"] = json!(2);
    let root = prefix_state(&owner, &request.to_string());
    assert_eq!(take_work(), [0, 1, 1, 1]);
    assert!(root.style(3).is_none());
    assert!(long.style(4).is_some());
    assert_eq!(
        root.payload_bytes() + 2 * std::mem::size_of::<u32>(),
        long.payload_bytes()
    );
    prefix_state(&owner, &request.to_string());
    assert_eq!(take_work(), [0, 0, 0, 0]);
}
#[test]
fn prefix_context_and_each_limit_change_declines_reuse() {
    use crate::css_resolve::prefix::take_work;
    let mutations = [
        ("/context/initialColor", json!("blue")),
        ("/context/initialFontFamily", json!("monospace")),
        ("/context/initialFontSize", json!("19px")),
        ("/context/unitBases", json!([["vw", 0.0], ["vh", 1.0]])),
        ("/context/fontSizeUnitBases", json!([["em", 14.0]])),
    ];
    for (path, value) in mutations {
        let (owner, _, _, compact) = assembly_owner();
        prefix_state(&owner, &compact);
        let mut changed: Value = serde_json::from_str(&compact).unwrap();
        changed["targetId"] = json!(3);
        assert_ne!(
            changed.pointer(path).unwrap(),
            &value,
            "mutation must change {path}"
        );
        *changed.pointer_mut(path).unwrap() = value;
        take_work();
        prefix_state(&owner, &changed.to_string());
        assert_eq!(take_work(), [2, 0, 2, 2], "{path}");
    }
    let (owner, _, _, compact) = assembly_owner();
    prefix_state(&owner, &compact);
    let initial: Value = serde_json::from_str(&compact).unwrap();
    for key in initial["limits"].as_object().unwrap().keys() {
        if key == "computation" {
            continue;
        }
        let mut changed = initial.clone();
        changed["targetId"] = json!(3);
        changed["limits"][key] = json!(changed["limits"][key].as_u64().unwrap() + 1);
        prefix_state(&owner, &compact);
        assert_ne!(changed, initial);
        take_work();
        prefix_state(&owner, &changed.to_string());
        assert_eq!(take_work(), [2, 0, 2, 2], "{key}");
    }
    for key in ["maxNesting", "maxOutputUnits", "maxTotalUnits"] {
        let mut changed = initial.clone();
        changed["targetId"] = json!(3);
        changed["limits"]["computation"][key] =
            json!(changed["limits"]["computation"][key].as_u64().unwrap() + 1);
        prefix_state(&owner, &compact);
        assert_ne!(changed, initial);
        take_work();
        prefix_state(&owner, &changed.to_string());
        assert_eq!(take_work(), [2, 0, 2, 2], "{key}");
    }
}
#[test]
fn prefix_bitwise_bases_and_order_are_not_interchangeable() {
    use crate::css_resolve::prefix::take_work;
    for (first, second) in [
        (json!([["vw", 0.0]]), json!([["vw", -0.0]])),
        (
            json!([["vw", 1.0], ["vh", 2.0]]),
            json!([["vh", 2.0], ["vw", 1.0]]),
        ),
        (json!([["vw", 1.0]]), json!([["vw", 1.0], ["vw", 1.0]])),
    ] {
        let (owner, _, _, compact) = assembly_owner();
        let mut request: Value = serde_json::from_str(&compact).unwrap();
        request["context"]["unitBases"] = first;
        prefix_state(&owner, &request.to_string());
        request["targetId"] = json!(3);
        request["context"]["unitBases"] = second;
        take_work();
        prefix_state(&owner, &request.to_string());
        assert_eq!(take_work(), [2, 0, 2, 2]);
    }
}
#[test]
fn complete_prefix_tight_limits_keep_original_errors_and_success_state() {
    let (owner, token, full, compact) = assembly_owner();
    let old = prefix_state(&owner, &compact);
    let before = owner.retained_bytes();
    for key in [
        "targets",
        "pathNodes",
        "inputUnits",
        "routingContexts",
        "retainedResultUnits",
        "inlineDeclarations",
        "valueRetainedUnits",
    ] {
        let mut bad: Value = serde_json::from_str(&compact).unwrap();
        bad["targetId"] = json!(3);
        bad["limits"][key] = json!(0);
        let mut expected: Value = serde_json::from_str(&full).unwrap();
        expected["targets"].as_array_mut().unwrap().truncate(2);
        expected["limits"][key] = json!(0);
        let slot = owner.matching.as_ref().unwrap();
        let actual = owner
            .resolve_assembled_style_state(
                &bad.to_string(),
                &token,
                &assembly_projection().to_string(),
            )
            .unwrap_err();
        let expected = slot
            .resolve_state(owner.model().unwrap(), &expected.to_string())
            .err()
            .unwrap();
        assert_eq!(actual, expected, "{key}");
        assert_eq!(owner.retained_bytes(), before, "{key}");
        assert!(std::sync::Arc::ptr_eq(
            &old,
            &prefix_state(&owner, &compact)
        ));
    }
}
#[test]
fn prefix_used_property_projection_never_returns_backing_descendants() {
    let (mut owner, mut input, mut graph, compact) = assembly_fixture();
    let inline = json!("width:50%;color:var(--tone)"
        .encode_utf16()
        .collect::<Vec<_>>());
    graph["nodes"][1]["inline"] = inline.clone();
    input["targets"][1]["inline"] = inline;
    owner
        .store_assembly_matching(
            &matching(&input).to_string(),
            &input["limits"].to_string(),
            &graph.to_string(),
        )
        .unwrap()
        .unwrap();
    let long = prefix_state(&owner, &compact.to_string());
    let original = long.legacy_wire().unwrap();
    let mut short = compact;
    short["targetId"] = json!(3);
    let view = prefix_state(&owner, &short.to_string());
    let mut projection = assembly_projection();
    projection["targetId"] = json!(3);
    let output: Value = serde_json::from_str(
        &crate::css_serialize::project_state(&view, &projection.to_string()).unwrap(),
    )
    .unwrap();
    let rows = output["targets"].as_array().unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| r["id"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        vec![2, 3]
    );
    assert!(rows[1]["usedProperties"]
        .as_array()
        .unwrap()
        .contains(&json!("width")));
    assert_eq!(long.legacy_wire().unwrap(), original);
    assert!(view.style(4).is_none());
    assert!(view.prefix(vec![2, 4].into_boxed_slice()).is_none());
}
#[test]
fn full_state_has_no_assembly_receipt_and_wide_rows_keep_order() {
    let (owner, _, full, _) = assembly_owner();
    let slot = owner.matching.as_ref().unwrap();
    let mut input: Value = serde_json::from_str(&full).unwrap();
    let base = input["targets"][0].clone();
    input["targets"] = json!((0..128)
        .map(|i| {
            let mut t = base.clone();
            t["id"] = json!(1000 + i);
            t["subjectId"] = json!(1000 + i);
            t["parentId"] = Value::Null;
            t["path"] = json!([1000 + i, 1]);
            t
        })
        .collect::<Vec<_>>());
    input["limits"]["targets"] = json!(128);
    input["limits"]["pathNodes"] = json!(8192);
    input["limits"]["routingContexts"] = json!(4096);
    input["limits"]["inputUnits"] = json!(1_048_576);
    input["limits"]["retainedResultUnits"] = json!(1_048_576);
    let state = slot
        .resolve_state(owner.model().unwrap(), &input.to_string())
        .unwrap();
    assert!(state.receipt.is_none());
    assert_eq!(state.order().len(), 128);
    crate::css_resolve::native_state::take_membership_checks();
    for id in 1000..1128 {
        assert!(state.style(id).is_some());
        assert!(state.renderer(id).is_some());
    }
    assert!(state.style(99999).is_none());
    let rows: Value = serde_json::from_str(&state.legacy_wire().unwrap()).unwrap();
    assert_eq!(
        crate::css_resolve::native_state::take_membership_checks(),
        0
    );
    assert_eq!(
        rows["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        (1000..1128).collect::<Vec<_>>()
    );
}
#[test]
fn unused_zero_matching_budget_preserves_success_and_declines_prefix() {
    use crate::css_resolve::prefix::take_work;
    let (owner, token, full, compact) = assembly_owner();
    prefix_state(&owner, &compact);
    let mut request: Value = serde_json::from_str(&compact).unwrap();
    request["targetId"] = json!(3);
    request["limits"]["matchingDecisions"] = json!(0);
    let mut full: Value = serde_json::from_str(&full).unwrap();
    full["targets"].as_array_mut().unwrap().truncate(2);
    full["limits"]["matchingDecisions"] = json!(0);
    let mut projection = assembly_projection();
    projection["targetId"] = json!(3);
    take_work();
    let actual = owner
        .resolve_assembled_style_state(&request.to_string(), &token, &projection.to_string())
        .unwrap();
    assert_eq!(take_work(), [2, 0, 2, 2]);
    assert_eq!(
        actual,
        owner
            .resolve_style_state(&full.to_string(), &token, &projection.to_string())
            .unwrap()
    );
}
#[test]
fn retained_view_survives_backing_entry_eviction_with_full_charge() {
    use crate::css_resolve::prefix::take_work;
    let (owner, token, _, compact) = assembly_owner();
    let initial_bytes = owner.retained_bytes();
    let long = prefix_state(&owner, &compact);
    let mut request: Value = serde_json::from_str(&compact).unwrap();
    request["targetId"] = json!(3);
    let wire = request.to_string();
    let view = prefix_state(&owner, &wire);
    let full_backing_charge = view.payload_bytes();
    assert_eq!(full_backing_charge + 4, long.payload_bytes());
    let mut projection = assembly_projection();
    projection["targetId"] = json!(3);
    let before = owner
        .resolve_assembled_style_state(&wire, &token, &projection.to_string())
        .unwrap();
    for size in 17..27 {
        let mut root = request.clone();
        root["targetId"] = json!(2);
        root["context"]["initialFontSize"] = json!(format!("{size}px"));
        prefix_state(&owner, &root.to_string());
        take_work();
        let retained = prefix_state(&owner, &wire);
        assert_eq!(take_work(), [0, 0, 0, 0]);
        assert!(std::sync::Arc::ptr_eq(&view, &retained));
        assert!(owner.retained_bytes() - initial_bytes <= 65536.0);
    }
    assert_eq!(view.payload_bytes(), full_backing_charge);
    assert_eq!(
        owner
            .resolve_assembled_style_state(&wire, &token, &projection.to_string())
            .unwrap(),
        before
    );
    projection["targetId"] = json!(4);
    assert!(owner
        .resolve_assembled_style_state(&wire, &token, &projection.to_string())
        .unwrap_err()
        .contains("StyleStateTargetMissing"));
    take_work();
    prefix_state(&owner, &compact);
    assert_eq!(take_work(), [3, 0, 3, 3]);
    assert!(long.style(4).is_some());
    assert!(view.style(4).is_none());
}
