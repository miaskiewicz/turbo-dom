"""Checks for the Chrome 158 generator's workspace output contract."""
import contextlib
import importlib.util
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).with_name("generate_158.py")
SPEC = importlib.util.spec_from_file_location("generate_158", SCRIPT)
GENERATOR = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(GENERATOR)


class OutputContractTests(unittest.TestCase):
    def test_default_output_is_cargo_patch_directory(self):
        self.assertEqual(GENERATOR.OUTPUT, GENERATOR.ROOT / "crate")

    def test_check_rejects_missing_and_drifted_output(self):
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp) / "crate"
            args = [str(SCRIPT), "--check", "--output", str(output)]
            with (mock.patch.object(sys, "argv", args),
                  mock.patch.object(GENERATOR, "verify_native_patches"),
                  mock.patch.object(GENERATOR, "source_archive"),
                  mock.patch.object(GENERATOR, "generate", return_value={"one": b"expected"})):
                with self.assertRaisesRegex(GENERATOR.GenerationError, "missing"):
                    GENERATOR.main()
                output.mkdir()
                (output / "one").write_bytes(b"wrong")
                with self.assertRaisesRegex(GENERATOR.GenerationError, "differs"):
                    GENERATOR.main()
                (output / "one").write_bytes(b"expected")
                GENERATOR.main()


class ByteIdentityTests(unittest.TestCase):
    def test_generated_text_avoids_platform_text_writes(self):
        self.generate_fixture()

    def test_crlf_checkout_inputs_are_rejected_without_repinning(self):
        for name in ("tests/fork_marker.rs", "README-158.md", "rustfmt.toml"):
            with self.subTest(name=name):
                self.generate_fixture(crlf=name)

    def generate_fixture(self, crlf=None):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / "source"
            (source / "tests").mkdir(parents=True)
            upstream = {"Cargo.toml": b"upstream\n", "tests/build.rs": b"test\n"}
            owned = {
                "tests/fork_marker.rs": b"// fork\n",
                "README-158.md": "# Fork café\n".encode("utf-8"),
                "rustfmt.toml": b'max_width = 100\n',
            }
            for name, data in owned.items():
                (source / name).write_bytes(data.replace(b"\n", b"\r\n") if name == crlf else data)
            expected = dict(upstream)
            expected.update({
                "Cargo.toml": "# manifest café\n".encode("utf-8"),
                "tests/fork_marker.rs": owned["tests/fork_marker.rs"],
                "README.md": owned["README-158.md"],
                "rustfmt.toml": owned["rustfmt.toml"],
            })
            pins = {"generated": {
                "files": len(expected), "tree_sha256": GENERATOR.tree_digest(expected),
                "key_files": {name: GENERATOR.sha256(data) for name, data in expected.items()},
            }}
            destination = root / "generated"
            with contextlib.ExitStack() as stack:
                for name, value in (
                    ("ROOT", source), ("PATCHES", ()), ("REMOVE", ()),
                    ("OWN_TESTS", ("fork_marker",)),
                ):
                    stack.enter_context(mock.patch.object(GENERATOR, name, value))
                stack.enter_context(mock.patch.object(GENERATOR, "extract", return_value=upstream))
                stack.enter_context(mock.patch.object(GENERATOR, "manifest",
                                                     return_value=expected["Cargo.toml"].decode("utf-8")))
                # On Windows write_text would translate LF, so no generated file
                # may depend on that platform-specific API in the first place.
                stack.enter_context(mock.patch.object(Path, "write_text",
                                                     side_effect=AssertionError("text-mode output")))
                if crlf:
                    with self.assertRaisesRegex(GENERATOR.GenerationError, "differs from pins"):
                        GENERATOR.generate(None, pins, destination)
                else:
                    self.assertEqual(GENERATOR.generate(None, pins, destination), expected)


GENERATION_SCRIPTS = ("scripts/generate_158.py", "scripts/prepare-generated.py")


def generates_v8(text):
    return any(script in text for script in GENERATION_SCRIPTS)


def generator_job_errors(workflow):
    """Inspect literal job steps without depending on a third-party YAML loader."""
    errors = []
    for job in re.split(r"(?=^  [A-Za-z0-9_-]+:\n)", workflow, flags=re.M):
        if not generates_v8(job):
            continue
        python_ready = False
        for step in re.split(r"(?=^      - )", job, flags=re.M):
            if "uses: actions/setup-python@" in step:
                version = re.search(r"python-version: ['\"]?(\d+)\.(\d+)", step)
                python_ready = (version is not None and tuple(map(int, version.groups())) >= (3, 11)
                                and not re.search(r"^        if:", step, re.M))
            if "run:" in step and generates_v8(step) and not python_ready:
                errors.append(job.splitlines()[0])
    return errors


class WorkflowPythonTests(unittest.TestCase):
    def test_all_generator_workflow_jobs_select_python_before_generation(self):
        workflows = SCRIPT.resolve().parents[3] / ".github" / "workflows"
        consumers = 0
        for path in sorted(workflows.glob("*.yml")):
            text = path.read_text()
            if generates_v8(text):
                consumers += 1
                with self.subTest(workflow=path.name):
                    self.assertEqual(generator_job_errors(text), [])
        self.assertGreater(consumers, 0)

    def test_windows_generator_jobs_preserve_checkout_bytes(self):
        workflow = SCRIPT.resolve().parents[3] / ".github/workflows/ci.yml"
        windows_jobs = 0
        for job in re.split(r"(?=^  [A-Za-z0-9_-]+:\n)", workflow.read_text(), flags=re.M):
            if "windows-latest" not in job or not generates_v8(job):
                continue
            windows_jobs += 1
            with self.subTest(job=job.splitlines()[0]):
                guard = job.index("git config --global core.autocrlf false")
                checkout = job.index("uses: actions/checkout@")
                self.assertLess(guard, checkout)
        self.assertEqual(windows_jobs, 2)

    def test_guard_rejects_late_old_and_conditional_python(self):
        setup = ("      - uses: actions/setup-python@v5\n"
                 "        with:\n          python-version: '3.12'\n")
        job = "  build:\n    steps:\n"
        for script in GENERATION_SCRIPTS:
            generate = "      - run: python3 " + script + " --download\n"
            with self.subTest(script=script):
                self.assertEqual(generator_job_errors(job + setup + generate), [])
                for steps in (generate + setup, setup.replace("3.12", "3.10") + generate,
                              setup.replace("        with:", "        if: runner.os == 'Linux'\n        with:") + generate):
                    with self.subTest(steps=steps):
                        self.assertEqual(generator_job_errors(job + steps), ["  build:"])


if __name__ == "__main__":
    unittest.main()
