"""Fail-closed checks for #487 shard evidence; no cargo or network calls."""
import importlib.util
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace

SPEC = importlib.util.spec_from_file_location("mutation_sweep", Path(__file__).with_name("mutation_sweep.py"))
ms = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ms)
IDENTITY = {"pins_sha256": "1" * 64, "generator_sha256": "2" * 64,
            "source_archive_sha256": "3" * 64, "generated_tree_sha256": "4" * 64}
SDK = {"target": "aarch64-unknown-linux-gnu", "archive": {"sha256": "a" * 64},
       "binding": {"sha256": "b" * 64}}


class MutationEvidenceTests(unittest.TestCase):
    def aggregate_fixture(self, root, target=""):
        with patch.object(ms, "source_clean", return_value=True), \
                patch.object(ms, "capture", return_value="one"), \
                patch.object(ms, "reviewed_source_identity", return_value=IDENTITY), \
                patch.object(ms, "reviewed_sdk_pairs", return_value={ms.sdk_identity(SDK)}):
            return ms.aggregate(root, target)

    def test_staged_only_change_is_not_a_clean_source(self):
        def capture(argv):
            return "staged.rs" if argv == ["git", "diff", "--cached", "--name-only"] else ""
        with patch.object(ms, "capture", side_effect=capture):
            self.assertFalse(ms.source_clean())

    def test_generator_failure_precedes_source_receipt(self):
        error = ms.subprocess.CalledProcessError(1, "generator")
        with patch.object(ms, "capture", side_effect=error) as capture:
            with self.assertRaises(ms.subprocess.CalledProcessError):
                ms.source_receipt("turbo-dom-browser-env")
        self.assertIn("--check", capture.call_args.args[0])
        self.assertEqual(capture.call_count, 1)

    def test_all_sdk_bypasses_fail_before_external_commands(self):
        for key in ("V8_FROM_SOURCE", "DOCS_RS", "DENO_TRYBUILD", "RUSTY_V8_SKIP_DOWNLOAD",
                    "RUSTY_V8_MIRROR", "RUSTY_V8_MIRROR_TAG", "RUSTY_V8_MIRROR_FALLBACK",
                    "RUSTY_V8_SRC_BINDING_URL"):
            with self.subTest(key=key), patch.dict(ms.os.environ, {key: "1"}, clear=True), \
                    patch.object(ms, "capture") as capture:
                with self.assertRaisesRegex(ValueError, key):
                    ms.sdk_receipt()
                capture.assert_not_called()

    def test_reviewed_identities_derive_from_actual_pin_and_generator_bytes(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            pins = root / "pins.json"
            generator = root / "generator.py"
            generator.write_bytes(b"reviewed generator")
            pins.write_text(json.dumps({"source": {"sha256": "3" * 64},
                                        "generated": {"tree_sha256": "4" * 64},
                                        "sdk_linux_arm64": {
                                            "target": SDK["target"], "archive_sha256": "a" * 64,
                                            "src_binding_sha256": "b" * 64}}))
            with patch.object(ms, "PINS_158", pins), patch.object(ms, "GENERATOR_158", generator):
                self.assertEqual(ms.reviewed_source_identity(), {
                    "pins_sha256": hashlib.sha256(pins.read_bytes()).hexdigest(),
                    "generator_sha256": hashlib.sha256(generator.read_bytes()).hexdigest(),
                    "source_archive_sha256": "3" * 64, "generated_tree_sha256": "4" * 64})
                self.assertEqual(ms.reviewed_sdk_pairs(), {ms.sdk_identity(SDK)})
                pins.write_text(json.dumps({"sdk_bad": {"target": "broken"}}))
                with self.assertRaisesRegex(ValueError, "invalid SDK pin"):
                    ms.reviewed_sdk_pairs()

    def test_sdk_receipt_requires_a_pinned_exact_pair_and_no_overrides(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            archive, binding = root / "sdk.a", root / "binding.rs"
            archive.write_bytes(b"patched archive")
            binding.write_bytes(b"generated binding")
            archive_hash = hashlib.sha256(archive.read_bytes()).hexdigest()
            binding_hash = hashlib.sha256(binding.read_bytes()).hexdigest()
            pins = root / "pins-158.json"
            pins.write_text(json.dumps({"sdk_linux_arm64": {
                "target": "aarch64-unknown-linux-gnu", "archive_sha256": archive_hash,
                "src_binding_sha256": binding_hash}}))
            env = {"RUSTY_V8_ARCHIVE": str(archive), "RUSTY_V8_ARCHIVE_SHA256": archive_hash,
                   "RUSTY_V8_SRC_BINDING_PATH": str(binding), "RUSTY_V8_SRC_BINDING_SHA256": binding_hash}
            with patch.object(ms, "PINS_158", pins), \
                    patch.object(ms, "capture", return_value="rustc 1.99\nhost: aarch64-unknown-linux-gnu"), \
                    patch.dict(ms.os.environ, env, clear=True):
                self.assertEqual(ms.sdk_identity(ms.sdk_receipt()),
                                 ("aarch64-unknown-linux-gnu", archive_hash, binding_hash))
                for changed in ({"RUSTY_V8_ARCHIVE_SHA256": "0" * 64},
                                {"RUSTY_V8_SRC_BINDING_SHA256": ""}, {"V8_FROM_SOURCE": "1"}):
                    with self.subTest(changed=changed), patch.dict(ms.os.environ, changed), \
                            self.assertRaises(ValueError):
                        ms.sdk_receipt()
                binding.write_bytes(b"tampered")
                with self.assertRaisesRegex(ValueError, "mismatch"):
                    ms.sdk_receipt()
                binding.write_bytes(b"other reviewed-looking binding")
                with patch.dict(ms.os.environ, {"RUSTY_V8_SRC_BINDING_SHA256": hashlib.sha256(binding.read_bytes()).hexdigest()}), \
                        self.assertRaisesRegex(ValueError, "not pinned"):
                    ms.sdk_receipt()
            with patch.object(ms, "PINS_158", pins), \
                    patch.object(ms, "capture", return_value="rustc 1.99\nhost: x86_64-unknown-linux-gnu"), \
                    patch.dict(ms.os.environ, env, clear=True), \
                    self.assertRaisesRegex(ValueError, "no reviewed Chrome 158 SDK"):
                ms.sdk_receipt()

    def write_outcomes(self, root, names, summaries=None):
        directory = root / "mutants.out"
        directory.mkdir()
        rows = []
        for index, name in enumerate(names):
            log, diff = f"{index}.log", f"{index}.diff"
            (directory / log).write_text("running 1 test\nactual compiler/test output")
            (directory / diff).write_text("actual changed source")
            rows.append({"scenario": {"Mutant": {"name": name}},
                         "summary": (summaries or {}).get(name, "CaughtMutant"),
                         "log_path": log, "diff_path": diff})
        (directory / "outcomes.json").write_text(json.dumps({"outcomes": rows, "total_mutants": len(rows)}))

    def test_reviewed_inventory_count_rejects_missing_new_or_duplicate_mutants(self):
        valid = [{"name":str(index)} for index in range(23)]
        ms.validate_inventory_count("worker_scope", valid)
        for items in (valid[:-1], valid + [{"name":"new"}], valid[:-1] + [valid[0]]):
            with self.subTest(items=items), self.assertRaisesRegex(ValueError, "inventory mismatch"):
                ms.validate_inventory_count("worker_scope", items)

    def test_reviewed_png_inventory_still_rejects_old_extra_and_duplicate_rows(self):
        valid = [{"name": f"png-{index}"} for index in range(1103)]
        ms.validate_inventory_count("paint_png", valid)
        for items in (valid[:1096], valid + [{"name": "unreviewed"}], valid[:-1] + [valid[0]]):
            with self.subTest(count=len(items)), self.assertRaisesRegex(ValueError, "inventory mismatch"):
                ms.validate_inventory_count("paint_png", items)

    def test_missing_mutant_cannot_pass(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.write_outcomes(root, ["one"])
            with self.assertRaisesRegex(ValueError, "coverage"):
                ms.outcomes(root, ["one", "two"])

    def test_unrecognized_outcome_cannot_pass(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.write_outcomes(root, ["one"], {"one": "IgnoredEquivalent"})
            with self.assertRaisesRegex(ValueError, "unknown"):
                ms.outcomes(root, ["one"])

    def test_mutant_without_raw_diff_cannot_pass(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.write_outcomes(root, ["one"])
            (root / "mutants.out/0.diff").unlink()
            with self.assertRaisesRegex(ValueError, "evidence"):
                ms.outcomes(root, ["one"])

    def test_cargo_cli_failure_is_not_a_caught_mutant(self):
        for log in ("error: unexpected argument 'column_rule' found", "running 0 tests"):
            with self.subTest(log=log), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                self.write_outcomes(root, ["one"])
                (root / "mutants.out/0.log").write_text(log)
                with self.assertRaisesRegex(ValueError, "did not execute any tests"):
                    ms.outcomes(root, ["one"])

    def test_mutation_compile_failure_does_not_require_test_execution(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.write_outcomes(root, ["one"], {"one": "Unviable"})
            (root / "mutants.out/0.log").write_text("error[E0277]: no Default implementation")
            self.assertEqual(ms.outcomes(root, ["one"])["one"]["summary"], "Unviable")

    def test_full_matrix_contains_every_target_and_is_bounded(self):
        jobs = ms.matrix("full")["include"]
        self.assertEqual(set(ms.TARGETS), {job["target"] for job in jobs})
        self.assertLessEqual(len(jobs), 32)
        self.assertEqual(len(jobs), len({job["id"] for job in jobs}))

    def test_paint_batches_fit_the_existing_global_job_budget(self):
        jobs = ms.matrix("full")["include"]
        png = [job for job in jobs if job["target"] == "paint_png"]
        self.assertEqual(len(png), 18)
        self.assertEqual([job["shard"] for job in png], list(range(18)))
        self.assertTrue(all(job["shards"] == 18 for job in png))
        self.assertLessEqual(len(jobs), 32)

    def test_matrix_still_rejects_excess_total_cost(self):
        plan = json.loads(ms.PLAN.read_text())
        plan["full_shards"] = {target: 24 for target in ms.TARGETS}
        with patch.object(ms.json, "loads", return_value=plan):
            with self.assertRaisesRegex(ValueError, "32-job ceiling"):
                ms.matrix("full")

    def test_mutation_step_keeps_incremental_and_time_caps(self):
        workflow = (ms.ROOT / ".github/workflows/mutation-sweep.yml").read_text()
        step = workflow.split("      - name: Baseline then deterministic mutation shard", 1)[1].split("      - name:", 1)[0]
        self.assertIn("CARGO_INCREMENTAL: 1", step)
        self.assertIn("timeout-minutes: 45", step)
        sweep = workflow.split("  sweep:", 1)[1].split("  aggregate:", 1)[0]
        self.assertIn("    timeout-minutes: 60", sweep)
        self.assertIn("max-parallel: 8", sweep)

    def test_targeted_full_recheck_covers_only_the_requested_file(self):
        jobs = ms.matrix("full", "event_handlers")["include"]
        self.assertEqual({job["target"] for job in jobs}, {"event_handlers"})
        self.assertEqual([job["shard"] for job in jobs], list(range(len(jobs))))
        self.assertTrue(all(job["mode"] == "full" for job in jobs))

    def test_unknown_recheck_target_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "unknown mutation target"):
            ms.matrix("full", "not-a-target")

    def test_painter_primary_reuses_existing_integration_oracles(self):
        png = ms.primary_cargo_targets("paint_png")
        svg = ms.primary_cargo_targets("paint_svg")
        self.assertEqual(png, ["--lib", "--test", "multicol_rule_chrome", "--test", "png_rule_progress"])
        self.assertEqual(ms.PRIMARY_FILTERS["paint_png"], ["paint_png::", "column_rule"])
        self.assertEqual(ms.PRIMARY_FILTERS["paint_svg"], ["paint_svg::", "column_rule"])
        self.assertEqual(svg, ["--lib", "--test", "multicol_rule_chrome", "--test", "svg_rule_progress"])
        self.assertEqual(ms.primary_cargo_targets("worker_scope"), ["--lib"])

    def test_in_place_uses_implicit_serial_execution(self):
        self.assertIn("--in-place", ms.mutation_flags())
        self.assertNotIn("--jobs", ms.mutation_flags())

    def run_fake_job(self, primary_count, inventory_count=23, primary_source_changed=False, fallback_times_out=False, baseline_seconds=1, caught_in_primary=False):
        calls = []

        def capture(argv):
            if argv == ["cargo", "mutants", "--version"]:
                return "cargo-mutants 27.1.0"
            if "--list" in argv:
                return json.dumps([{"name":f"one-{index}", "file":"crates/turbo-dom-browser-env/src/worker_scope.rs", "span":{"start":{"line":1}}} for index in range(inventory_count)])
            if "metadata" in argv:
                return "{}"
            self.fail(f"unexpected command {argv}")

        def command(argv, log):
            calls.append((argv, log.name))
            if log.name == "all-targets.log" and fallback_times_out:
                raise ms.subprocess.TimeoutExpired(argv, 1)
            log.write_text(f"test result: ok. {primary_count} passed; 0 failed;" if log.name == "primary-baseline.log"
                           else "actual command output")
            if log.name in {"lib.log", "all-targets.log"}:
                directory = log.parent / ("lib" if log.name == "lib.log" else "all-targets")
                summary = "MissedMutant" if log.name == "lib.log" and not caught_in_primary else "CaughtMutant"
                names = [f"one-{index}" for index in range(23)]
                self.write_outcomes(directory, names, dict.fromkeys(names, summary))
            return {"argv": argv, "exit_code": 0, "seconds": baseline_seconds if log.name == "baseline-test.log" else 1}

        with tempfile.TemporaryDirectory() as temp:
            args = SimpleNamespace(output=temp, target="worker_scope", mode="full", shard=0, shards=1)
            with patch.object(ms, "capture", capture), patch.object(ms, "command", command), \
                    patch.object(ms, "source_clean", return_value=True), \
                    patch.object(ms, "sdk_receipt", return_value=SDK), \
                    patch.object(ms, "source_receipt", side_effect=[{"commit":"one", "tree":"one", "v8_source_identity": IDENTITY},
                        {"commit":"changed" if primary_source_changed else "one", "tree":"one", "v8_source_identity": IDENTITY},
                        {"commit":"one", "tree":"one", "v8_source_identity": IDENTITY}]), \
                    patch.dict(ms.os.environ, {}, clear=True):
                result = ms.run_job(args)
            report = json.loads((Path(temp) / "summary.json").read_text())
        return result, calls, report

    def test_primary_source_mismatch_stops_before_full_fallback(self):
        result, calls, report = self.run_fake_job(11, primary_source_changed=True)
        self.assertEqual(result, 1)
        self.assertIn("primary mutation runner did not restore", report["error"])
        self.assertFalse(any(name == "all-targets.log" for _, name in calls))
        self.assertFalse(report.get("primary_phase_complete", False))

    def test_fallback_timeout_retains_verified_primary_phase_without_acceptance(self):
        result, _, report = self.run_fake_job(11, fallback_times_out=True)
        self.assertEqual(result, 1)
        self.assertTrue(report["primary_phase_complete"])
        self.assertFalse(report["ok"])

    def test_slow_successful_baseline_does_not_require_unused_fallback(self):
        result, calls, report = self.run_fake_job(11, baseline_seconds=551, caught_in_primary=True)
        self.assertEqual(result, 0)
        self.assertTrue(report["ok"])
        self.assertFalse(any(name == "all-targets.log" for _, name in calls))

    def test_slow_baseline_still_refuses_required_fallback_above_ceiling(self):
        result, calls, report = self.run_fake_job(11, baseline_seconds=551)
        self.assertEqual(result, 1)
        self.assertTrue(report["primary_phase_complete"])
        self.assertIn("900-second fallback ceiling", report["error"])
        self.assertFalse(any(name == "all-targets.log" for _, name in calls))

    def test_inventory_drift_stops_before_building_or_testing(self):
        result, calls, report = self.run_fake_job(11, inventory_count=10)
        self.assertEqual(result, 1)
        self.assertIn("inventory mismatch", report["error"])
        self.assertEqual(report["actual_inventory_count"], 10)
        self.assertEqual(calls, [])

    def test_browser_primary_filters_do_not_filter_full_fallback(self):
        result, calls, _ = self.run_fake_job(11)
        self.assertEqual(result, 0)
        primary = next(argv for argv, name in calls if name == "lib.log")
        fallback = next(argv for argv, name in calls if name == "all-targets.log")
        self.assertIn("worker_scope::", primary)
        self.assertEqual(primary[-3:], ["--", "--", "worker_scope::"])
        self.assertNotIn("worker_scope::", fallback)
        self.assertIn("--all-targets", fallback)

    def test_selection_diff_matches_current_text_and_deduplicates_lines(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "a.rs").write_text("first\nsecond\nthird\n")
            items = [{"name":name, "file":"a.rs", "span":{"start":{"line":line}}}
                     for name, line in (("one", 2), ("two", 2), ("three", 3))]
            result = ms.selection_diff(items, ["three", "two", "one"], root)
            self.assertEqual(result.count("@@"), 4)
            self.assertIn("+second\n", result)
            self.assertIn("+third\n", result)
            self.assertNotIn("+first\n", result)
            self.assertIn("@@ -1,0 +2,1 @@", result)
            self.assertIn("@@ -2,0 +3,1 @@", result)
            self.assertFalse(any(line.startswith("-") for line in result.splitlines()[2:]))

    def test_exact_replay_rejects_struct_field_extras_before_mutation(self):
        item = {"name":"wanted", "file":"crates/turbo-dom-browser-env/src/worker_scope.rs", "span":{"start":{"line":1}}}
        with tempfile.TemporaryDirectory() as temp, patch.object(ms, "capture", return_value='[{"name":"wanted"},{"name":"unexpected field"}]'):
            with self.assertRaisesRegex(ValueError, "unexpected mutants"):
                ms.exact_replay_filters([], [item], ["wanted"], Path(temp))

    def test_exact_replay_requires_exact_preflight_inventory(self):
        item = {"name":"wanted", "file":"crates/turbo-dom-browser-env/src/worker_scope.rs", "span":{"start":{"line":1}}}
        for response in ('[]', '[{"name":"wanted"},{"name":"wanted"}]'):
            with self.subTest(response=response), tempfile.TemporaryDirectory() as temp, patch.object(ms, "capture", return_value=response):
                with self.assertRaisesRegex(ValueError, "unexpected mutants"):
                    ms.exact_replay_filters([], [item], ["wanted"], Path(temp))

    def test_zero_test_filtered_baseline_stops_before_mutating(self):
        result, calls, report = self.run_fake_job(0)
        self.assertEqual(result, 1)
        self.assertIn("zero tests", report["error"])
        self.assertFalse(any(name == "lib.log" for _, name in calls))

    def test_fallback_budget_uses_test_phase_only(self):
        self.assertEqual(ms.full_fallback_timeout({"phase":"Test", "exit_code":0, "seconds":355}), 740)
        self.assertEqual(ms.full_fallback_timeout({"phase":"Test", "exit_code":0, "seconds":135}), 300)
        self.assertEqual(ms.full_fallback_timeout({"phase":"Test", "exit_code":0, "seconds":435}), 900)

    def test_fallback_rejects_build_or_combined_phase(self):
        for phase in ("Build", "BuildAndTest", None):
            with self.subTest(phase=phase), self.assertRaises(ValueError):
                ms.full_fallback_timeout({"phase":phase, "exit_code":0, "seconds":355})

    def test_fallback_rejects_missing_or_invalid_duration(self):
        for value in ({}, {"phase":"Test", "exit_code":0},
                      *({"phase":"Test", "exit_code":0, "seconds":v}
                        for v in (None, "355", True, 0, -1, float("nan"), float("inf")))):
            with self.subTest(value=value), self.assertRaises(ValueError):
                ms.full_fallback_timeout(value)

    def test_fallback_rejects_failed_baseline(self):
        with self.assertRaises(ValueError):
            ms.full_fallback_timeout({"phase":"Test", "exit_code":1, "seconds":355})

    def test_fallback_ceiling_fails_instead_of_silently_clamping(self):
        with self.assertRaisesRegex(ValueError, "ceiling"):
            ms.full_fallback_timeout({"phase":"Test", "exit_code":0, "seconds":435.1})

    def test_targeted_full_aggregate_cannot_claim_complete_project_scope(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            ms.write_json(root / "summary.json", {"ok":True, "mode":"full", "commit":"one", "tree":"one",
                "target":"event_handlers", "all_names":["one"], "selected_names":["one"],
                "sdk": SDK, "v8_source_identity": IDENTITY})
            self.aggregate_fixture(root, "event_handlers")
            result = json.loads((root / "aggregate.json").read_text())
            self.assertTrue(result["ok"])
            self.assertFalse(result["complete_scope"])
            with self.assertRaisesRegex(ValueError, "scope"):
                self.aggregate_fixture(root)

    def test_partial_full_artifacts_cannot_pass(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            for target in ms.TARGETS:
                directory = root / target
                directory.mkdir()
                ms.write_json(directory / "summary.json", {
                    "ok": True, "mode": "full", "commit": "one", "tree": "one",
                    "target": target, "all_names": [target + "1", target + "2"],
                    "selected_names": [target + "1"], "sdk": SDK, "v8_source_identity": IDENTITY,
                })
            with self.assertRaisesRegex(ValueError, "incomplete full"):
                self.aggregate_fixture(root)

    def test_aggregate_rejects_missing_or_mixed_sdk_and_source_identity(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            one = root / "one"
            two = root / "two"
            one.mkdir()
            two.mkdir()
            base = {"ok": True, "mode": "full", "commit": "one", "tree": "one",
                    "target": "event_handlers", "all_names": ["a", "b"],
                    "v8_source_identity": IDENTITY, "sdk": SDK}
            ms.write_json(one / "summary.json", dict(base, selected_names=["a"]))
            variants = [dict(base, selected_names=["b"], sdk=None),
                        dict(base, selected_names=["b"], sdk=dict(SDK, target="other")),
                        dict(base, selected_names=["b"], v8_source_identity={})]
            for changed in variants:
                with self.subTest(changed=changed):
                    ms.write_json(two / "summary.json", changed)
                    with self.assertRaises(ValueError):
                        self.aggregate_fixture(root, "event_handlers")

    def test_aggregate_rejects_uniform_stale_or_fabricated_receipts(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            base = {"ok": True, "mode": "full", "commit": "one", "tree": "one",
                    "target": "event_handlers", "all_names": ["a"], "selected_names": ["a"],
                    "v8_source_identity": IDENTITY, "sdk": SDK}
            variants = [dict(base, v8_source_identity=dict(IDENTITY, generator_sha256="5" * 64)),
                        dict(base, sdk=dict(SDK, binding={"sha256": "c" * 64}))]
            for report in variants:
                with self.subTest(report=report):
                    ms.write_json(root / "summary.json", report)
                    with self.assertRaises(ValueError):
                        self.aggregate_fixture(root, "event_handlers")

    def test_aggregate_rejects_dirty_or_wrong_checkout(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            ms.write_json(root / "summary.json", {"ok": True, "mode": "full", "commit": "one", "tree": "one",
                "target": "event_handlers", "all_names": ["a"], "selected_names": ["a"],
                "v8_source_identity": IDENTITY, "sdk": SDK})
            with patch.object(ms, "source_clean", return_value=False), \
                    self.assertRaisesRegex(ValueError, "checkout must be clean"):
                ms.aggregate(root, "event_handlers")
            with patch.object(ms, "source_clean", return_value=True), \
                    patch.object(ms, "capture", return_value="different"), \
                    self.assertRaisesRegex(ValueError, "differs from aggregator checkout"):
                ms.aggregate(root, "event_handlers")

    def test_rust_regex_literal_does_not_escape_spaces(self):
        self.assertEqual(ms.rust_regex_literal("a.rs: replace foo -> bool with true"),
                         r"a\.rs: replace foo \-> bool with true")


if __name__ == "__main__":
    unittest.main()
