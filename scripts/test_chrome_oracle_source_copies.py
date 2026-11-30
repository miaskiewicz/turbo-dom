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

    def test_complete_parser_matrix_copy_matches_original_chrome_control(self):
        self.assertEqual(
            (ROOT / "crates/turbo-dom/tests/fixtures/rtdom_core_chrome158.json").read_bytes(),
            (FIXTURES / "html_parser_matrix_chrome158.json").read_bytes(),
        )


if __name__ == "__main__":
    unittest.main()
