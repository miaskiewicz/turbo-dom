"""Unit tests for scripts/publish-crates.py (no network, no cargo).

  python3 -m unittest discover -s scripts -p 'test_*.py'
"""
import importlib.util
import json
import tomllib
import tempfile
from types import SimpleNamespace
import unittest
import urllib.error
import copy
from unittest.mock import patch
from pathlib import Path

HERE = Path(__file__).resolve().parent
_SPEC = importlib.util.spec_from_file_location("publish_crates", HERE / "publish-crates.py")
pc = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(pc)


def fake(responses):
    calls = []

    def fetch(url):
        calls.append(url)
        value = responses.get(url)
        return value.pop(0) if isinstance(value, list) else value

    fetch.calls = calls
    return fetch


class IndexTest(unittest.TestCase):
    def test_sparse_index_paths(self):
        self.assertEqual(pc.index_path("a"), "1/a")
        self.assertEqual(pc.index_path("ab"), "2/ab")
        self.assertEqual(pc.index_path("abc"), "3/a/abc")
        self.assertEqual(pc.index_path("turbo-dom"), "tu/rb/turbo-dom")
        self.assertEqual(pc.index_path("Turbo-DOM-v8"), "tu/rb/turbo-dom-v8")

    def test_indexed_versions_reads_every_line_and_handles_a_missing_crate(self):
        url = "https://index.crates.io/tu/rb/turbo-dom"
        body = b'{"name":"turbo-dom","vers":"0.5.8"}\n{"name":"turbo-dom","vers":"0.6.0"}\n'
        self.assertEqual(pc.indexed_versions("turbo-dom", fake({url: body})), {"0.5.8", "0.6.0"})
        self.assertEqual(pc.indexed_versions("turbo-dom", fake({})), set())

    def test_wait_index_polls_until_listed(self):
        url = "https://index.crates.io/tu/rb/turbo-dom"
        listed = b'{"vers":"0.6.0"}\n'
        fetch = fake({url: [None, b'{"vers":"0.5.8"}\n', listed]})
        sleeps = []
        pc.wait_index("turbo-dom", "0.6.0", attempts=5, fetch=fetch, sleep=sleeps.append)
        self.assertEqual((len(fetch.calls), len(sleeps)), (3, 2))

    def test_wait_index_gives_up(self):
        with self.assertRaises(RuntimeError):
            pc.wait_index("turbo-dom", "0.6.0", attempts=3, fetch=fake({}), sleep=lambda _: None)


class PublishedTest(unittest.TestCase):
    API = "https://crates.io/api/v1/crates/turbo-dom/0.6.0"

    def test_absent_and_present(self):
        self.assertFalse(pc.published("turbo-dom", "0.6.0", fake({})))
        body = json.dumps({"version": {"crate": "turbo-dom", "num": "0.6.0"}}).encode()
        self.assertTrue(pc.published("turbo-dom", "0.6.0", fake({self.API: body})))

    def test_a_mismatched_answer_is_fatal(self):
        body = json.dumps({"version": {"crate": "turbo-dom", "num": "0.5.8"}}).encode()
        with self.assertRaises(ValueError):
            pc.published("turbo-dom", "0.6.0", fake({self.API: body}))


class ForkPublishTest(unittest.TestCase):
    def test_fork_manifest_is_published_and_waited_before_raster(self):
        from unittest.mock import patch
        calls = []
        with patch.object(pc.subprocess, "run", side_effect=lambda command, **kwargs: calls.append(command)), \
             patch.object(pc, "published", return_value=False), \
             patch.object(pc, "wait_index", side_effect=lambda name, version: calls.append(["wait", name, version])):
            pc.publish()
        fork = next(i for i, command in enumerate(calls) if any("turbo-dom-tiny-skia/crate/Cargo.toml" in item for item in command))
        self.assertEqual(calls[fork + 1], ["wait", "turbo-dom-tiny-skia", "0.11.4"])
        raster = next(i for i, command in enumerate(calls) if "publish" in command and "turbo-dom-raster" in command)
        self.assertLess(fork, raster)
        self.assertNotIn("--no-verify", calls[fork])


class PatchTest(unittest.TestCase):
    def test_path_to_registry_transition_resolves_before_selecting_package(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "crates/turbo-dom-v8").mkdir(parents=True)
            (root / "crates/turbo-dom-v8/pins-158.json").write_text('{"version":"158.0.0"}')
            (root / "Cargo.toml").write_text('[workspace]\n[patch.crates-io]\nv8={path="local"}\n')
            lock = 'version=4\n[[package]]\nname="turbo-dom-v8"\nversion="158.0.0"\n'
            (root / "Cargo.lock").write_text(lock)
            calls = []
            def run(command, **kwargs):
                calls.append(command)
                if command[1] == "metadata":
                    (root / "Cargo.lock").write_text(lock + 'source="registry+https://github.com/rust-lang/crates.io-index"\nchecksum="abc"\n')
                    return SimpleNamespace(stdout=json.dumps({"packages": [{"name": "turbo-dom-v8",
                        "version": "158.0.0", "links": "rusty_v8",
                        "source": "registry+https://github.com/rust-lang/crates.io-index"}]}))
                return SimpleNamespace(returncode=0)
            with patch.object(pc, "REPO", root), patch.object(pc.subprocess, "run", side_effect=run):
                pc.drop_v8_patch()
                pc.drop_v8_patch()  # A retry still verifies the registry graph.
            self.assertEqual(calls[1], ["cargo", "metadata", "--format-version", "1"])
            self.assertFalse(any("update" in call for call in calls))
            self.assertNotIn("patch", tomllib.loads((root / "Cargo.toml").read_text()))

    def test_only_registry_v8_source_may_change_in_lockfile(self):
        before = {"version": 4, "package": [
            {"name": "other", "version": "1.0.0"},
            {"name": "turbo-dom-v8", "version": "158.0.0", "dependencies": ["other"]}]}
        after = copy.deepcopy(before)
        after["package"][1].update(source="registry+https://github.com/rust-lang/crates.io-index", checksum="a" * 64)
        pc.require_unchanged_dependencies(before, after)
        for field in ("version", "dependencies"):
            changed = copy.deepcopy(after)
            changed["package"][0][field] = "different"
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "beyond the V8 source"):
                pc.require_unchanged_dependencies(before, changed)

    def test_registry_v8_identity_and_unique_graph_are_required(self):
        valid = {"name": "turbo-dom-v8", "version": "158.0.0", "links": "rusty_v8",
                 "source": "registry+https://github.com/rust-lang/crates.io-index"}
        pc.require_registry_v8({"packages": [valid]}, "158.0.0")
        for change in ({"source": None}, {"source": "git+https://example.test/v8"},
                       {"version": "150.4.2"}, {"links": None}):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "crates.io distribution"):
                pc.require_registry_v8({"packages": [dict(valid, **change)]}, "158.0.0")
        with self.assertRaisesRegex(ValueError, "exactly one"):
            pc.require_registry_v8({"packages": [valid, dict(valid, name="v8")]}, "158.0.0")

    def test_strip_the_root_manifest_patch_keeps_everything_else(self):
        text = (pc.REPO / "Cargo.toml").read_text()
        before = tomllib.loads(text)
        stripped = pc.strip_patch_section(text)
        after = tomllib.loads(stripped)
        before.pop("patch", None)
        self.assertEqual(after, before)
        self.assertNotIn("turbo-dom-v8 candidate", stripped.split("[profile.profiling]")[-1])

    def test_strip_a_middle_table_and_its_comment(self):
        text = '[a]\nx = 1\n\n# pre-publish only\n[patch.crates-io]\nv = { git = "g" }\n\n[b]\ny = 2\n'
        stripped = pc.strip_patch_section(text)
        self.assertEqual(tomllib.loads(stripped), {"a": {"x": 1}, "b": {"y": 2}})
        self.assertNotIn("pre-publish", stripped)

    def test_no_patch_is_a_no_op(self):
        self.assertEqual(pc.strip_patch_section("[a]\nx = 1\n"), "[a]\nx = 1\n")

    def test_publish_order_follows_the_dependency_graph(self):
        self.assertEqual(pc.ORDER, ["turbo-dom", "turbo-dom-taffy", "turbo-dom-layout", "turbo-dom-tiny-skia", "turbo-dom-raster", "turbo-dom-browser-env"])
        for position, name in enumerate(pc.ORDER):
            if name in pc.OWNED_GENERATED:
                self.assertEqual(pc.workspace_version(name), {"turbo-dom-tiny-skia": "0.11.4", "turbo-dom-taffy": "0.8.3"}[name])
                continue
            deps = tomllib.loads((pc.REPO / "crates" / name / "Cargo.toml").read_text())["dependencies"]
            for dep in deps.values():
                if isinstance(dep, dict) and "path" in dep:
                    sibling = dep.get("package", Path(dep["path"]).name)
                    self.assertIn(sibling, pc.ORDER[:position], f"{name} needs {sibling} published first")


if __name__ == "__main__":
    unittest.main()


class RegistryFailureTest(unittest.TestCase):
    def test_denial_is_not_an_absent_version(self):
        url = "https://crates.io/api/v1/crates/example/0.8.8"
        with patch.object(pc.urllib.request, "urlopen", side_effect=urllib.error.HTTPError(url, 403, "denied", {}, None)):
            with self.assertRaises(urllib.error.HTTPError):
                pc.fetch(url)
        with patch.object(pc.urllib.request, "urlopen", side_effect=urllib.error.HTTPError(url, 404, "absent", {}, None)):
            self.assertIsNone(pc.fetch(url))
