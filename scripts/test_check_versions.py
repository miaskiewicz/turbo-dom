"""Unit tests for scripts/check-versions.py's Cargo.lock and README snippet checks.

  python3 -m unittest discover -s scripts -p 'test_*.py'
"""
import importlib.util
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
_SPEC = importlib.util.spec_from_file_location("check_versions", HERE / "check-versions.py")
cv = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(cv)


def lock(*packages):
    blocks = ["version = 4\n"]
    for name, version, source in packages:
        block = f'[[package]]\nname = "{name}"\nversion = "{version}"\n'
        if source:
            block += f'source = "{source}"\n'
        blocks.append(block)
    return "\n".join(blocks)


GIT = "git+https://github.com/miaskiewicz/turbo-dom?rev=a#a"
OURS = [("turbo-dom-parser", "0.8.0", None), ("turbo-dom", "0.8.0", None),
        ("turbo-dom-layout", "0.8.0", None), ("turbo-dom-raster", "0.8.0", None),
        ("turbo-dom-browser-env", "0.8.0", None), ("turbo-dom-v8", "150.4.1", GIT),
        ("itertools", "0.13.0", "registry+https://github.com/rust-lang/crates.io-index")]


class SkiaForkTests(unittest.TestCase):
    def test_separate_alias_version_and_duplicate_lock_checks(self):
        pins = {"package": "turbo-dom-tiny-skia", "version": "0.11.4"}
        spec = {"package": pins["package"], "version": "=0.11.4", "path": "../turbo-dom-tiny-skia/crate"}
        raster = {"dependencies": {"tiny-skia": spec}, "dev-dependencies": {"tiny-skia": dict(spec)}}
        self.assertEqual(cv.tiny_skia_errors(pins, raster), [])
        raster["dev-dependencies"]["tiny-skia"]["version"] = "0.8.7"
        self.assertEqual(len(cv.tiny_skia_errors(pins, raster)), 1)
        current = OURS + [(pins["package"], "0.11.4", None)]
        self.assertEqual(cv.lock_errors(lock(*current), "0.8.0", "150.4.1", "0.11.4"), [])
        self.assertEqual(len(cv.lock_errors(lock(*(current + [current[-1]])), "0.8.0", "150.4.1", "0.11.4")), 1)


class LockTests(unittest.TestCase):
    def test_a_current_lock_passes(self):
        self.assertEqual(cv.lock_errors(lock(*OURS), "0.8.0", "150.4.1"), [])

    def test_a_stale_workspace_crate_fails(self):
        # The 0.8.0 release PR's lock still had the root parser crate at 0.7.1.
        stale = [("turbo-dom-parser", "0.7.1", None)] + OURS[1:]
        self.assertEqual(cv.lock_errors(lock(*stale), "0.8.0", "150.4.1"),
                         ["Cargo.lock locks turbo-dom-parser at ['0.7.1'], expected 0.8.0"])

    def test_the_fork_must_be_locked_at_the_pins_version(self):
        self.assertEqual(cv.lock_errors(lock(*OURS), "0.8.0", "150.4.2"),
                         ["Cargo.lock locks turbo-dom-v8 at ['150.4.1'], expected 150.4.2"])

    def test_a_missing_or_duplicated_package_fails(self):
        missing = [package for package in OURS if package[0] != "turbo-dom-raster"]
        doubled = OURS + [("turbo-dom-v8", "150.4.0", "registry+x")]
        self.assertEqual(cv.lock_errors(lock(*missing), "0.8.0", "150.4.1"),
                         ["Cargo.lock locks turbo-dom-raster at nothing, expected 0.8.0"])
        self.assertEqual(cv.lock_errors(lock(*doubled), "0.8.0", "150.4.1"),
                         ["Cargo.lock locks turbo-dom-v8 at ['150.4.1', '150.4.0'], expected 150.4.1"])


class PathDependencyTests(unittest.TestCase):
    def test_optional_root_aliases_and_workspace_path_versions_are_checked(self):
        current = {"dependencies": {"turbo_dom_core": {
            "package": "turbo-dom", "path": "crates/turbo-dom", "optional": True, "version": "0.8.7"}}}
        self.assertEqual(cv.path_dependency_errors("Cargo.toml", current, "0.8.7"), [])
        current["dependencies"]["turbo_dom_core"]["version"] = "0.8.6"
        self.assertEqual(cv.path_dependency_errors("Cargo.toml", current, "0.8.7"),
                         ["""Cargo.toml: path dependency turbo_dom_core needs version = "0.8.7" (has '0.8.6')"""])


class SnippetTests(unittest.TestCase):
    def test_snippets_naming_the_release_pass(self):
        text = ('turbo-dom = "0.8"\nturbo-dom-layout = { version = "0.8.0", default-features = false }\n'
                'cargo add turbo-dom        # turbo-dom = "0.8"; MSRV 1.89\n'
                'v8 = { package = "turbo-dom-v8", version = "~150.4" }\n')
        self.assertEqual(cv.snippet_errors("README.md", text, "0.8.0"), [])

    def test_a_previous_release_snippet_fails(self):
        text = 'x\nturbo-dom-raster = "0.8"\nturbo-dom-browser-env = { version = "0.7", features = ["test-support"] }\n'
        self.assertEqual(cv.snippet_errors("crates/x/README.md", text, "0.8.0"),
                         ['crates/x/README.md:3: turbo-dom-browser-env = "0.7", release is 0.8'])



class TaffyForkTests(unittest.TestCase):
    def setUp(self):
        self.pins = {"package": "turbo-dom-taffy", "version": "0.8.3"}
        self.spec = {"package": "turbo-dom-taffy", "version": "=0.8.3", "path": "../turbo-dom-taffy/crate", "features": ["detailed_layout_info", "css-unit-flex"]}
        self.layout = {"dependencies": {"taffy": self.spec}}
        self.generated = {"package": {"name": "turbo-dom-taffy", "version": "0.8.3"}, "lib": {"name": "taffy"}}

    def test_exact_pins_features_and_generated_identity(self):
        self.assertEqual(cv.taffy_errors(self.pins, self.layout), [])
        self.assertEqual(cv.taffy_errors(self.pins, self.layout, self.generated), [])
        self.assertEqual(cv.path_dependency_errors("layout", self.layout, "0.8.11"), [])
        for section, key, wrong in [("package", "name", "taffy"), ("package", "version", "0.8.2"), ("lib", "name", "wrong")]:
            value = self.generated[section][key]
            self.generated[section][key] = wrong
            self.assertTrue(cv.taffy_errors(self.pins, self.layout, self.generated))
            self.generated[section][key] = value

    def test_wrong_alias_version_or_absent_features_fails(self):
        for value in ["0.8.3", {}, {"package": "taffy", "version": "=0.8.3"}, {"package": "turbo-dom-taffy", "version": "=0.8.2"}]:
            self.assertTrue(cv.taffy_errors(self.pins, {"dependencies": {"taffy": value}}))
        for features in [[], ["css-unit-flex"], ["detailed_layout_info"]]:
            self.spec["features"] = features
            self.assertTrue(cv.taffy_errors(self.pins, self.layout))
        del self.spec["features"]
        self.assertTrue(cv.taffy_errors(self.pins, self.layout))

    def test_lock_requires_one_exact_owned_version(self):
        row = ("turbo-dom-taffy", "0.8.3", None)
        self.assertEqual(cv.lock_errors(lock(*(OURS + [row])), "0.8.0", "150.4.1", taffy_version="0.8.3"), [])
        for rows in [OURS, OURS + [row, row], OURS + [("turbo-dom-taffy", "0.8.2", None)]]:
            self.assertTrue(cv.lock_errors(lock(*rows), "0.8.0", "150.4.1", taffy_version="0.8.3"))


if __name__ == "__main__":
    unittest.main()


class CssArtifactVersionTests(unittest.TestCase):
    def test_exact_release_admission_and_error_are_required(self):
        source = "backendVersion !== '0.8.8'; expected ABI 1, version 0.8.8)"
        self.assertEqual(cv.css_artifact_version_errors(source, "0.8.8"), [])
        self.assertTrue(cv.css_artifact_version_errors(source, "0.8.9"))
        self.assertTrue(cv.css_artifact_version_errors(source.replace("version 0.8.8)", "version 0.8.7)"), "0.8.8"))
