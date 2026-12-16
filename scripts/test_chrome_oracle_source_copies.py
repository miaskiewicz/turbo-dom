"""Keep crate-local published Chrome controls equal to their runnable scripts."""

from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "crates/turbo-dom-browser-env/tests/fixtures"


class ChromeOracleSourceCopies(unittest.TestCase):
    def test_crate_local_probe_copies_match_runnable_scripts(self):
        for script, fixture in (
            ("v8-syntax-chrome-control.mjs", "v8_syntax_chrome158.mjs"),
            ("navigator-profile-chrome-control.mjs", "navigator_profile_chrome158.mjs"),
        ):
            with self.subTest(script=script):
                self.assertEqual(
                    (ROOT / "scripts" / script).read_bytes(),
                    (FIXTURES / fixture).read_bytes(),
                )

    def test_browser_test_sources_stay_inside_published_crate(self):
        for source, fixture in (
            ("harness/dom-wpt/oracles/event-target-order-chrome-158.json", "event-target-order-chrome-158.json"),
            ("test/fixtures/dom-conformance-records.js", "dom-conformance-records.js"),
            ("harness/dom-wpt/oracles/htmlcollection-priority-chrome-158.json", "htmlcollection-priority-chrome-158.json"),
            ("harness/dom-wpt/oracles/pi-toggle-chrome-158.json", "pi-toggle-chrome-158.json"),
            ("harness/dom-wpt/oracles/pi-attribute-range-chrome-158.json", "pi-attribute-range-chrome-158.json"),
            ("harness/dom-wpt/oracles/pi-attribute-terminator-chrome-158.json", "pi-attribute-terminator-chrome-158.json"),
            ("harness/dom-wpt/oracles/pi-attribute-reparse-order-chrome-158.json", "pi-attribute-reparse-order-chrome-158.json"),
            ("test/fixtures/dom-conformance-scope-chrome158.json", "dom-conformance-scope-chrome158.json"),
            ("test/fixtures/dom-conformance-scope-probe.js", "dom-conformance-scope-probe.js"),
            ("test/fixtures/pi-current-standard.js", "pi-current-standard.js"),
            ("scripts/rust-document-strict-probe.js", "rust-document-strict-probe.js"),
            ("test/fixtures/rust-document-strict-chrome158.json", "rust-document-strict-chrome158.json"),
            ("scripts/rust-legacy-selector-probe.js", "rust-legacy-selector-probe.js"),
            ("test/fixtures/rust-legacy-selector-chrome158.json", "rust-legacy-selector-chrome158.json"),
            ("scripts/rust-listener-errors-probe.js", "rust-listener-errors-probe.js"),
            ("test/fixtures/rust-listener-errors-chrome158.json", "rust-listener-errors-chrome158.json"),
            ("docs/evidence/dom-conformance-v0.8.11/tag-collection-adoption/chrome-158.json", "chrome-158.json"),
            ("scripts/tag-collection-adoption-chrome-control.mjs", "tag-collection-adoption-chrome-control.mjs"),
            ("harness/dom-wpt/oracles/xml-pi-name-chrome-158.json", "xml-pi-name-chrome-158.json"),
            ("harness/dom-wpt/oracles/xml-pi-emoji-chrome-158.json", "xml-pi-emoji-chrome-158.json"),
            ("harness/dom-wpt/oracles/xml-pi-upper-plane-chrome-158.json", "xml-pi-upper-plane-chrome-158.json"),
            ("harness/dom-wpt/oracles/xml-pi-feminine-chrome-158.json", "xml-pi-feminine-chrome-158.json"),
            ("harness/dom-wpt/oracles/dom-error-chrome-158.json", "dom-error-chrome-158.json"),
            ("harness/dom-wpt/oracles/attr-prefix-chrome-158.json", "attr-prefix-chrome-158.json"),
            ("harness/dom-wpt/oracles/xml-pi-ordinal-chrome-158.json", "xml-pi-ordinal-chrome-158.json"),
            ("harness/dom-wpt/oracles/xml-pi-legacy-points-chrome-158.json", "xml-pi-legacy-points-chrome-158.json"),
            ("docs/evidence/dom-conformance-v0.8.11/queue-microtask/queue-microtask-chrome-control.cjs", "queue-microtask-chrome-control.cjs"),
            ("docs/evidence/dom-conformance-v0.8.11/queue-microtask/queue-microtask-chrome-158.json", "queue-microtask-chrome-158.json"),
            ("docs/evidence/dom-conformance-v0.8.11/queue-microtask/queue-microtask-chrome-shape.cjs", "queue-microtask-chrome-shape.cjs"),
            ("docs/evidence/dom-conformance-v0.8.11/queue-microtask/queue-microtask-chrome-shape-158.json", "queue-microtask-chrome-shape-158.json"),
            ("docs/evidence/dom-conformance-v0.8.11/queue-microtask/queue-microtask-chrome-proxy.cjs", "queue-microtask-chrome-proxy.cjs"),
            ("docs/evidence/dom-conformance-v0.8.11/queue-microtask/queue-microtask-chrome-proxy-158.json", "queue-microtask-chrome-proxy-158.json"),
            ("harness/dom-wpt/oracles/cdata-split-chrome.mjs", "cdata-split-chrome.mjs"),
            ("harness/dom-wpt/oracles/xml-toggle-chrome.mjs", "xml-toggle-chrome.mjs"),
            ("harness/dom-wpt/oracles/xml-attribute-lookup-chrome.mjs", "xml-attribute-lookup-chrome.mjs"),
        ):
            with self.subTest(source=source):
                self.assertEqual(
                    (ROOT / source).read_bytes(),
                    (FIXTURES / "published-controls" / fixture).read_bytes(),
                )

    def test_complete_parser_matrix_copy_matches_original_chrome_control(self):
        self.assertEqual(
            (ROOT / "crates/turbo-dom/tests/fixtures/rtdom_core_chrome158.json").read_bytes(),
            (FIXTURES / "html_parser_matrix_chrome158.json").read_bytes(),
        )


if __name__ == "__main__":
    unittest.main()
