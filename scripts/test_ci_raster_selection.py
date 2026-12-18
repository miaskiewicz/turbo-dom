"""Offline controls for the actual CI job predicates and partial raster matrix."""
import ast
import itertools
import json
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github/workflows/ci.yml"
FULL_JOBS = {"build", "promise-host", "test", "wasm", "layout", "raster", "v8", "msrv",
             "guards", "complexity-rust", "complexity-js", "coverage"}


def job_blocks(text):
    body = text.split("\njobs:\n", 1)[1]
    starts = list(re.finditer(r"^  ([a-z][a-z0-9_-]*):\s*$", body, re.M))
    return {match[1]: body[match.start():starts[i + 1].start() if i + 1 < len(starts) else len(body)]
            for i, match in enumerate(starts)}


def evaluate(node):
    """Interpret only the boolean/comparison grammar used by these job guards."""
    if isinstance(node, ast.Constant):
        return node.value
    if isinstance(node, ast.BoolOp):
        values = [evaluate(value) for value in node.values]
        if isinstance(node.op, ast.And):
            return all(values)
        if isinstance(node.op, ast.Or):
            return any(values)
    if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not):
        return not evaluate(node.operand)
    if isinstance(node, ast.Compare) and len(node.ops) == 1:
        left, right = evaluate(node.left), evaluate(node.comparators[0])
        if isinstance(node.ops[0], ast.Eq):
            return left == right
        if isinstance(node.ops[0], ast.NotEq):
            return left != right
    raise ValueError(f"unsupported CI condition grammar: {ast.dump(node)}")


def selected(blocks, event, raster=False, arm=False, darwin=False):
    active = set()
    for name, block in blocks.items():
        match = re.search(r"^    if:\s*\$\{\{\s*(.*?)\s*\}\}\s*$", block, re.M)
        if match is None:
            active.add(name)
            continue
        expression = match[1].replace("github.event_name", repr(event))
        expression = expression.replace("inputs.darwin", str(darwin))
        expression = expression.replace("inputs.raster_only", str(raster))
        expression = expression.replace("inputs.v8_arm64_only", str(arm))
        expression = expression.replace("&&", " and ").replace("||", " or ")
        expression = re.sub(r"!(?!=)", "not ", expression)
        if evaluate(ast.parse(expression.strip(), mode="eval").body):
            active.add(name)
    return active


class RasterSelectionTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = WORKFLOW.read_text()
        cls.jobs = job_blocks(cls.text)

    def test_manual_full_release_can_include_macos_without_publication(self):
        dispatch = self.text.split("  workflow_dispatch:\n", 1)[1].split("  workflow_call:\n", 1)[0]
        self.assertRegex(dispatch, r"darwin:\n(?:        .*\n)*?        type: boolean\n        default: false")
        self.assertEqual(selected(self.jobs, "workflow_dispatch"), FULL_JOBS)
        for name in ("build", "promise-host", "layout", "raster", "v8"):
            with self.subTest(job=name):
                self.assertIn("inputs.darwin", self.jobs[name])
        self.assertNotIn("cargo publish", self.text)
        self.assertNotIn("npm publish", self.text)

    def test_optional_host_matrix_requires_real_release_targets_and_stays_out_of_partial_modes(self):
        block = self.jobs["promise-host"]
        matrix = re.search(r"fromJSON\(inputs.darwin && '([^']+)' \|\| '([^']+)'\)", block)
        self.assertIsNotNone(matrix)
        release = json.loads(matrix[1])
        regular = json.loads(matrix[2])
        plan = json.loads((ROOT / "native-promise/inventory.json").read_text())
        self.assertEqual([row["target"] for row in release], plan["targets"])
        self.assertEqual([row["target"] for row in regular], [target for target in plan["targets"] if target != "darwin-arm64"])
        self.assertIn("node-version: " + plan["nodeVersion"], block)
        self.assertIn("TURBO_DOM_PROMISE_HOST_REQUIRED: '1'", block)
        self.assertIn("TURBO_DOM_PROMISE_HOST_EXPECTED_TARGET: ${{ matrix.target }}", block)
        for raster, arm in [(True, False), (False, True), (True, True)]:
            with self.subTest(raster=raster, arm=arm):
                self.assertNotIn("promise-host", selected(self.jobs, "workflow_dispatch", raster=raster, arm=arm))

    def test_collection_release_job_is_qualified_and_never_part_of_partial_modes(self):
        block = self.jobs["collection-host"]
        for event in ("workflow_dispatch", "workflow_call", "pull_request"):
            self.assertEqual(selected(self.jobs, event, darwin=True), FULL_JOBS | {"collection-host"})
            self.assertNotIn("collection-host", selected(self.jobs, event))
        for raster, arm in [(True, False), (False, True), (True, True)]:
            self.assertNotIn("collection-host", selected(self.jobs, "workflow_dispatch", raster=raster, arm=arm, darwin=True))
        for requirement in ("needs: [build, promise-host]", "runs-on: macos-15", "node-version: 26.11.0",
                            "name: bindings-aarch64-apple-darwin", "name: promise-host-node147-darwin-arm64",
                            "TURBO_DOM_COLLECTION_HOST_REQUIRED: '1'", "TURBO_DOM_PROMISE_HOST_REQUIRED: '1'",
                            "node --test test/native-collections.test.mjs test/promise-host-native.test.mjs",
                            "python scripts/collection-host-artifacts.py check", "name: collection-host-node147-darwin-arm64"):
            self.assertIn(requirement, block)
        self.assertNotIn("continue-on-error", block)
        self.assertLess(block.index("Execute actual collection semantics"), block.index("actions/upload-artifact"))
        plan = json.loads((ROOT / "native-collections/inventory.json").read_text())
        self.assertEqual(plan["targets"], ["darwin-arm64"])
        for workflow in ("publish.yml", "publish-resume.yml"):
            text = (ROOT / ".github/workflows" / workflow).read_text()
            self.assertLess(text.index("name: collection-host-node147-darwin-arm64"), text.index("collection-host-artifacts.py bundle"))
            self.assertLess(text.index("collection-host-artifacts.py bundle"), text.index("run: npm run check:artifacts"))
        scripts = json.loads((ROOT / "package.json").read_text())["scripts"]
        self.assertIn("collection-host-artifacts.py check", scripts["check:artifacts"])

    def test_partial_input_is_manual_boolean_default_false(self):
        dispatch = self.text.split("  workflow_dispatch:\n", 1)[1].split("  workflow_call:\n", 1)[0]
        self.assertRegex(dispatch, r"raster_only:\n(?:        .*\n)*?        type: boolean\n        default: false")
        reusable = self.text.split("  workflow_call:\n", 1)[1].split("\nconcurrency:", 1)[0]
        self.assertNotIn("raster_only", reusable)
        self.assertNotIn("v8_arm64_only", reusable)

    def test_full_pr_and_reusable_job_sets_include_optional_host(self):
        for event, raster, arm in itertools.product(("pull_request", "workflow_call"), (False, True), (False, True)):
            with self.subTest(event=event, raster=raster, arm=arm):
                self.assertEqual(selected(self.jobs, event, raster, arm), FULL_JOBS)
        self.assertEqual(selected(self.jobs, "workflow_dispatch"), FULL_JOBS)

    def test_manual_raster_only_has_no_sdk_or_unrelated_jobs(self):
        self.assertEqual(selected(self.jobs, "workflow_dispatch", raster=True), {"raster-partial"})
        partial = self.jobs["raster-partial"]
        self.assertIn("name: PARTIAL raster /", partial)
        self.assertNotIn("build_158_sdk", partial)
        self.assertNotIn("RUSTY_V8_ARCHIVE", partial)
        self.assertNotIn("cargo nextest", partial)
        self.assertIn("python3 scripts/prepare-generated.py --download", partial)

    def test_existing_arm64_partial_selection_is_preserved(self):
        self.assertEqual(selected(self.jobs, "workflow_dispatch", arm=True), {"v8"})
        self.assertIn("inputs.v8_arm64_only", self.jobs["v8"])
        self.assertIn("PARTIAL ARM64 /", self.jobs["v8"])

    def test_conflicting_manual_modes_fail_closed_without_builds(self):
        self.assertEqual(selected(self.jobs, "workflow_dispatch", raster=True, arm=True), {"partial-mode-conflict"})
        guard = self.jobs["partial-mode-conflict"]
        self.assertIn("exit 1", guard)
        self.assertNotIn("cargo ", guard)

    def test_exact_three_feature_rows_keep_declared_budgets(self):
        partial = self.jobs["raster-partial"]
        rows = re.findall(r"- \{ label: (\w+), features: '([^']*)', timeout: (\d+) \}", partial)
        self.assertEqual(rows, [("default", "", "600"), ("avif", "--features avif", "4800"),
                                ("jxl", "--features jxl", "600")])
        self.assertIn("fail-fast: false", partial)
        self.assertIn("runs-on: ubuntu-latest", partial)

    def test_complete_commands_strict_dependency_flags_and_raster_floor(self):
        partial = self.jobs["raster-partial"]
        for command in ("RUSTFLAGS: '-D warnings'", "python3 scripts/install-tarpaulin-ci.py",
                        "cargo clippy -p turbo-dom-raster --all-targets ${{ matrix.features }} -- -D warnings",
                        "cargo test -p turbo-dom-raster ${{ matrix.features }}",
                        '"$HOME/.cache/turbo-dom-tarpaulin/bin/cargo-tarpaulin" tarpaulin --engine llvm -p turbo-dom-raster ${{ matrix.features }}',
                        "--include-files 'crates/turbo-dom-raster/src/*'", "--fail-under 99.9",
                        "--timeout ${{ matrix.timeout }} --out Json --out Stdout"):
            self.assertIn(command, partial)
        self.assertNotIn("--ignore-tests", partial)
        self.assertNotIn("--skip", partial)
        self.assertNotIn("continue-on-error", partial)
        self.assertNotIn("--no-verify", partial)
        self.assertIn("if: always()", partial)
        self.assertIn("name: partial-raster-${{ matrix.label }}", partial)

    def test_normal_raster_and_coverage_commands_still_exist(self):
        raster, coverage = self.jobs["raster"], self.jobs["coverage"]
        self.assertIn("run: cargo test -p turbo-dom-raster\n", raster)
        for feature in ("avif", "jxl"):
            self.assertIn(f"cargo test -p turbo-dom-raster --features {feature}", raster)
        for feature in ("", "--features avif", "--features jxl"):
            self.assertRegex(coverage, r"crate: turbo-dom-raster,\s+floor: 99\.9, features: '" + re.escape(feature) + "'")

    def test_full_avif_coverage_matches_partial_headroom(self):
        self.assertRegex(self.jobs["coverage"], r"crate: turbo-dom-raster,\s+floor: 99\.9, features: '--features avif', label: turbo-dom-raster-avif, timeout: 4800")
        self.assertRegex(self.jobs["coverage"], r"crate: turbo-dom-browser-env,\s+floor: 97\.5, features: '--features host-internals,test-support', timeout: 3600")

    def test_browser_budget_keeps_full_blocking_coverage(self):
        coverage = self.jobs["coverage"]
        browser_rows = [line for line in coverage.splitlines()
                        if "- { crate: turbo-dom-browser-env," in line]
        self.assertEqual(len(browser_rows), 1)
        self.assertIn("--timeout ${{ matrix.timeout || 600 }}", coverage)
        self.assertIn("--fail-under ${{ matrix.floor }}", coverage)
        for bypass in ("--ignore-tests", "--skip", "continue-on-error", "--no-run"):
            self.assertNotIn(bypass, coverage)
        self.assertIn("if: always()", coverage)

    def test_non_raster_coverage_floors_match_release_policy(self):
        coverage = self.jobs["coverage"]
        for crate, floor in (("turbo-dom", "100"), ("turbo-dom-layout", "99.75"),
                             ("turbo-dom-browser-env", "97.5")):
            with self.subTest(crate=crate):
                self.assertRegex(coverage, r"crate: " + crate + r",\s+floor: " + re.escape(floor) + ",")
        self.assertIn("strict + 99.9% coverage", self.jobs["raster-partial"])

    def test_parser_coverage_keeps_floor_and_allows_whole_binary(self):
        coverage = self.jobs["coverage"]
        self.assertRegex(coverage, r"crate: turbo-dom-parser,\s+floor: 100, features: '', files: 'src/core.rs', timeout: 1800")
        self.assertIn("--timeout ${{ matrix.timeout || 600 }}", coverage)


if __name__ == "__main__":
    unittest.main()
