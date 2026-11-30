//! Actual Chrome focus lifecycle observations, including paired no-activeElement-read controls.
use super::*;
use sha2::{Digest, Sha256};

const PROBE: &str = include_str!("../tests/oracles/focus-removal-587/probe.js");
const CASES: &str = include_str!("../tests/oracles/focus-removal-587/cases.json");
const CONTROL: &str =
    include_str!("../tests/oracles/focus-removal-587/chrome-stable-formatted.json");

fn control() -> serde_json::Value {
    let collector = include_str!("../tests/oracles/focus-removal-587/collect.mjs");
    let sources: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/oracles/focus-removal-587/source-sha256.json"
    ))
    .unwrap();
    for (name, source) in [
        ("probe.js", PROBE),
        ("collect.mjs", collector),
        ("cases.json", CASES),
    ] {
        assert_eq!(
            sources[name],
            format!("{:x}", Sha256::digest(source.as_bytes()))
        );
    }
    assert_eq!(
        format!("{:x}", Sha256::digest(CONTROL.as_bytes())),
        "ab9284f38425f15bf458934a915cd83a9c6dfd8c45e65cabbc42d0ad764b33f4"
    );
    let receipt: serde_json::Value = serde_json::from_str(CONTROL).unwrap();
    assert_eq!(receipt["sources"], sources);
    assert_eq!(receipt["channel"], "Stable");
    assert_eq!(receipt["browser"], "158.0.8127.88");
    assert_eq!(receipt["v8"], "15.8.62.31");
    assert_eq!(
        receipt["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(receipt["result"]["cases"].as_object().unwrap().len(), 88);
    receipt
}
fn compare_cases() {
    let receipt = control();
    let names: Vec<String> = serde_json::from_str(CASES).unwrap();
    assert_eq!(names.len(), 88);
    let mut differences = Vec::new();
    for name in names {
        let expected = &receipt["result"]["cases"][&name];
        assert!(
            expected.get("unsupported").is_none(),
            "Unsupported oracle case: {name}"
        );
        let input = format!("({PROBE})({})", serde_json::to_string(&name).unwrap());
        let actual = reference_target::probe_harness::run(&input);
        reference_target::probe_harness::differences(&name, &actual, expected, &mut differences);
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
#[test]
fn focused_removal_event_order_matches_reviewed_chrome_587() {
    compare_cases();
}

struct RestoreSnapshot(bool);
impl Drop for RestoreSnapshot {
    fn drop(&mut self) {
        SNAPSHOT_PATH_FOR_TEST.with(|value| value.set(self.0));
    }
}
fn from_snapshot(compare: fn(), drivers: usize) {
    tests::init_v8();
    snapshot_blob().expect("captured focus factory belongs to the snapshot");
    let previous = SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true));
    let _restore = RestoreSnapshot(previous);
    let scripts = ENGINE_SCRIPTS_RUN.with(std::cell::Cell::get);
    compare();
    assert_eq!(ENGINE_SCRIPTS_RUN.with(std::cell::Cell::get), scripts + drivers, "only the existing virtual-clock driver runs once per probe; snapshot installs must not bootstrap a replacement focus capability");
}
#[test]
fn focused_removal_event_order_matches_chrome_after_snapshot_rehydration_587() {
    from_snapshot(compare_cases, 88);
}
thread_local! {
    static GC_COLLECTION_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static GC_RECLAIMED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
fn collect_during_listener(
    scope: &mut v8::PinScope,
    _: v8::FunctionCallbackArguments,
    _: v8::ReturnValue,
) {
    scope.low_memory_notification();
    let report = collect_native_storage(
        scope,
        turbo_dom_parser::rtdom::tree::CollectionBudget {
            max_nodes: 100_000,
            max_edges: 1_000_000,
            max_payload_bytes: 16 * 1024 * 1024,
        },
        16,
    )
    .expect("bounded collection during focus listener");
    GC_COLLECTION_CALLS.with(|value| value.set(value.get() + 1));
    GC_RECLAIMED.with(|value| {
        value.set(
            value.get()
                + report
                    .documents
                    .iter()
                    .map(|(_, report)| report.reclaimed_nodes)
                    .sum::<usize>(),
        )
    });
}
fn install_collection(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    bind_method(scope, global, "__gcFocus", collect_during_listener);
}
#[test]
fn focused_removal_retains_native_identity_across_listener_gc_and_adoption_587() {
    GC_COLLECTION_CALLS.with(|value| value.set(0));
    GC_RECLAIMED.with(|value| value.set(0));
    let receipt = control();
    let probe = PROBE
        .replace(
            r#"checkpoint("reentry-before");"#,
            r#"__gcFocus(); checkpoint("reentry-before");"#,
        )
        .replace(
            r#"checkpoint("reentry-after");"#,
            r#"__gcFocus(); checkpoint("reentry-after");"#,
        );
    assert_eq!(
        probe.matches("__gcFocus()").count(),
        2,
        "both real collection boundaries must be installed"
    );
    let mut differences = Vec::new();
    for name in [
        "reentry-reinsert",
        "reentry-adopt",
        "reentry-adopt-focus",
        "adopt-listener-edit",
        "append-listener-cycle",
    ] {
        let source = format!("({probe})({})", serde_json::to_string(name).unwrap());
        let actual = reference_target::probe_harness::run_with_setup(&source, install_collection);
        reference_target::probe_harness::differences(
            name,
            &actual,
            &receipt["result"]["cases"][name],
            &mut differences,
        );
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
    assert_eq!(GC_COLLECTION_CALLS.with(std::cell::Cell::get), 10);
    assert!(
        GC_RECLAIMED.with(std::cell::Cell::get) > 0,
        "the ownership proof must include positive native reclamation"
    );
}

const BOUNDARY_PROBE: &str = include_str!("../tests/oracles/focus-removal-587-boundaries/probe.js");
fn boundary_control() -> serde_json::Value {
    let source =
        include_str!("../tests/oracles/focus-removal-587-boundaries/chrome-reentry-v2.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(source.as_bytes())),
        "70e566b0f95f16df3b49eadf41c08c3c6e292ab7740d93a8fc2e618803270108"
    );
    let control: serde_json::Value = serde_json::from_str(source).unwrap();
    let sources: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/oracles/focus-removal-587-boundaries/source-sha256.json"
    ))
    .unwrap();
    for (name, source) in [
        ("probe.js", BOUNDARY_PROBE),
        (
            "collect.mjs",
            include_str!("../tests/oracles/focus-removal-587-boundaries/collect.mjs"),
        ),
        (
            "cases.json",
            include_str!("../tests/oracles/focus-removal-587-boundaries/cases.json"),
        ),
    ] {
        assert_eq!(
            sources[name],
            format!("{:x}", Sha256::digest(source.as_bytes()))
        );
    }
    assert_eq!(control["sources"], sources);
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(control["v8"], "15.8.62.31");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(control["result"]["cases"].as_object().unwrap().len(), 24);
    control
}
fn compare_boundaries() {
    let control = boundary_control();
    let mut differences = Vec::new();
    for (name, expected) in control["result"]["cases"].as_object().unwrap() {
        let source = format!(
            "({BOUNDARY_PROBE})({})",
            serde_json::to_string(name).unwrap()
        );
        let actual = reference_target::probe_harness::run(&source);
        reference_target::probe_harness::differences(name, &actual, expected, &mut differences);
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn focus_mutation_boundary_matches_chrome_587() {
    compare_boundaries();
}
#[test]
fn focus_mutation_boundary_matches_chrome_from_snapshot_587() {
    from_snapshot(compare_boundaries, 24);
}
#[test]
fn focus_mutation_boundary_retains_owner_after_collection_587() {
    GC_COLLECTION_CALLS.with(|value| value.set(0));
    GC_RECLAIMED.with(|value| value.set(0));
    let control = boundary_control();
    let probe = BOUNDARY_PROBE
        .replace(
            r#"if (kind === "frame-focus-remove") frame.remove();"#,
            r#"if (kind === "frame-focus-remove") { frame.remove(); __gcFocus(); }"#,
        )
        .replace(
            r#"else if (kind === "frame-focus-adopt") inert.body.append(frame);"#,
            r#"else if (kind === "frame-focus-adopt") { inert.body.append(frame); __gcFocus(); }"#,
        )
        .replace(
            "child.body.append(destination);",
            "child.body.append(destination); __gcFocus();",
        )
        .replace(
            "destination.append(input);",
            "destination.append(input); if (kind === 'outer-click-nested-focus') __gcFocus();",
        )
        .replace(
            "sourceOther.append(input);",
            "sourceOther.append(input); __gcFocus();",
        )
        .replace(
            r#"if (kind.endsWith("remove")) reference.remove();"#,
            r#"if (kind.endsWith("remove")) { reference.remove(); __gcFocus(); }"#,
        )
        .replace(
            "else inert.body.append(reference);",
            "else { inert.body.append(reference); __gcFocus(); }",
        );
    assert_eq!(probe.matches("__gcFocus()").count(), 9);
    let mut differences = Vec::new();
    for name in [
        "frame-focus-remove",
        "frame-focus-adopt",
        "foreign-append-adopt-destination",
        "outer-click-nested-focus",
        "foreign-append-source-rehome",
        "same-insert-reference-remove",
        "same-insert-reference-adopt",
        "same-replace-old-adopt",
        "foreign-insert-reference-remove",
        "foreign-insert-reference-adopt",
    ] {
        let source = format!("({probe})({})", serde_json::to_string(name).unwrap());
        let actual = reference_target::probe_harness::run_with_setup(&source, install_collection);
        reference_target::probe_harness::differences(
            name,
            &actual,
            &control["result"]["cases"][name],
            &mut differences,
        );
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
    assert_eq!(GC_COLLECTION_CALLS.with(std::cell::Cell::get), 10);
    assert!(GC_RECLAIMED.with(std::cell::Cell::get) > 0);
}

const SHADOW_PROBE: &str = include_str!("../tests/oracles/focus-removal-587-shadow/probe.js");
fn shadow_control() -> serde_json::Value {
    let source = include_str!("../tests/oracles/focus-removal-587-shadow/chrome-noncomposed.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(source.as_bytes())),
        "395f231f2dceea6cc9af28eaffaf8fc5b5e420b84c2327e4ad2efb94f99417f3"
    );
    let control: serde_json::Value = serde_json::from_str(source).unwrap();
    let sources: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/oracles/focus-removal-587-shadow/source-sha256.json"
    ))
    .unwrap();
    for (name, source) in [
        ("probe.js", SHADOW_PROBE),
        (
            "collect.mjs",
            include_str!("../tests/oracles/focus-removal-587-shadow/collect.mjs"),
        ),
        (
            "cases.json",
            include_str!("../tests/oracles/focus-removal-587-shadow/cases.json"),
        ),
    ] {
        assert_eq!(
            sources[name],
            format!("{:x}", Sha256::digest(source.as_bytes()))
        );
    }
    assert_eq!(control["sources"], sources);
    assert_eq!(control["channel"], "Stable");
    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(control["v8"], "15.8.62.31");
    assert_eq!(
        control["executableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    assert_eq!(control["result"]["cases"].as_object().unwrap().len(), 14);
    control
}
fn compare_shadow_paths() {
    let control = shadow_control();
    let mut differences = Vec::new();
    for (name, expected) in control["result"]["cases"].as_object().unwrap() {
        let source = format!("({SHADOW_PROBE})({})", serde_json::to_string(name).unwrap());
        let actual = reference_target::probe_harness::run(&source);
        reference_target::probe_harness::differences(name, &actual, expected, &mut differences);
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
#[test]
fn focused_shadow_paths_remain_dispatch_time_paths_after_adoption_587() {
    compare_shadow_paths();
}
#[test]
fn focused_shadow_paths_remain_dispatch_time_paths_after_snapshot_587() {
    from_snapshot(compare_shadow_paths, 14);
}
#[test]
fn focused_shadow_paths_remain_dispatch_time_paths_after_collection_587() {
    GC_COLLECTION_CALLS.with(|value| value.set(0));
    GC_RECLAIMED.with(|value| value.set(0));
    let control = shadow_control();
    let probe = SHADOW_PROBE.replace(
        "foreign.body.append(input);",
        "foreign.body.append(input); __gcFocus();",
    );
    assert_eq!(probe.matches("__gcFocus()").count(), 1);
    let mut differences = Vec::new();
    for (name, expected) in control["result"]["cases"].as_object().unwrap() {
        let source = format!("({probe})({})", serde_json::to_string(name).unwrap());
        let actual = reference_target::probe_harness::run_with_setup(&source, install_collection);
        reference_target::probe_harness::differences(name, &actual, expected, &mut differences);
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
    assert_eq!(GC_COLLECTION_CALLS.with(std::cell::Cell::get), 14);
    assert!(GC_RECLAIMED.with(std::cell::Cell::get) > 0);
}
