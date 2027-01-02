"""Offline checks for clean-checkout source preparation and its CI placement."""
import importlib.util
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("prepare_generated", ROOT / "scripts/prepare-generated.py")
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)


class PreparationTests(unittest.TestCase):
    def test_both_source_generators_run_and_sdk_policy_is_unchanged(self):
        runner = Mock()
        with patch.object(p, "prepare_taffy") as owned:
            p.prepare(False, runner)
        owned.assert_called_once_with(False, runner)
        commands = [call.args[0] for call in runner.call_args_list]
        self.assertEqual([Path(command[1]).relative_to(ROOT).as_posix() for command in commands], list(p.GENERATORS))
        self.assertTrue(all(command[-1] == "--write" and "--download" not in command for command in commands))
        self.assertTrue(all(call.kwargs["check"] for call in runner.call_args_list))
        self.assertFalse(any("SDK" in argument or "RUSTY_V8" in argument for command in commands for argument in command))

    def test_download_is_explicit_and_failure_stops_later_generation(self):
        runner = Mock(side_effect=RuntimeError("pinned V8 source refused"))
        with self.assertRaises(RuntimeError):
            p.prepare(True, runner)
        self.assertEqual(runner.call_count, 1)
        self.assertIn("--download", runner.call_args.args[0])

    def test_direct_native_and_benchmark_entrypoints_prepare_before_cargo(self):
        import json
        script = (ROOT / "scripts/agent/build-napi.sh").read_text()
        self.assertLess(script.index('python3 "$REPO/scripts/prepare-generated.py" --download'),
                        script.index("exec npx --no-install napi"))
        scripts = json.loads((ROOT / "package.json").read_text())["scripts"]
        self.assertEqual(scripts["prebench:compare:all"], "python3 scripts/prepare-generated.py --download")
        self.assertNotIn("turbo-dom-v8/scripts/generate.py", (ROOT / "README.md").read_text())

    def test_linux_snapshot_copies_and_verifies_both_generated_dependencies(self):
        script = (ROOT / "scripts/agent/linux-arm64-browser-env.sh").read_text()
        manifest = script.index('source_manifest "$run/source" > "$run/source-manifest.json"')
        for crate, generator in (("turbo-dom-v8", "generate_158.py"),
                                 ("turbo-dom-tiny-skia", "generate.py")):
            copy = f'cp -cR "$repo/crates/{crate}/crate" "$run/source/crates/{crate}/crate"'
            self.assertLess(script.index(copy), manifest)
            self.assertLess(script.index(f'$run/source/crates/{crate}/scripts/{generator}'), manifest)

    def test_each_workspace_cargo_ci_job_prepares_sources_before_cargo(self):
        # Split the supported workflow jobs without a YAML dependency. Ignore comments.
        import re
        for name in ("ci.yml", "mutation-sweep.yml"):
            text = (ROOT / ".github/workflows" / name).read_text()
            for job in re.split(r"(?m)^  [a-zA-Z0-9_-]+:\s*$", text)[1:]:
                active = "\n".join(line for line in job.splitlines() if not line.lstrip().startswith("#"))
                cargo = re.search(r"\bcargo (?:build|test|check|clippy|metadata|fmt|tarpaulin)\b", active)
                if cargo:
                    prep = active.find("scripts/prepare-generated.py --download")
                    self.assertGreaterEqual(prep, 0, name)
                    self.assertLess(prep, cargo.start(), name)


if __name__ == "__main__":
    unittest.main()
