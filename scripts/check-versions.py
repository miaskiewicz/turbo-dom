#!/usr/bin/env python3
"""Check that every turbo-dom release version agrees (CI guard + publish preflight).

  check-versions.py [--tag vX.Y.Z]

- npm `package.json`, both root `package-lock.json` entries, the root
  `turbo-dom-parser` crate and the four workspace crates (turbo-dom, -layout, -raster,
  -browser-env) carry the same version;
- every intra-workspace path dependency also names that version (`version = "X.Y.Z"`,
  required to publish), and turbo-dom-browser-env requires turbo-dom-v8 `~<pins
  version without patch>`; raster normal/dev tiny-skia aliases name the independently
  pinned turbo-dom-tiny-skia version; layout aliases the independently pinned
  turbo-dom-taffy package with its native allocation hooks enabled; `crates/turbo-dom-v8/pins-158.json` keeps its upstream-derived
  version;
- `Cargo.lock` locks the root crate and the four workspace crates at that version and
  turbo-dom-v8, turbo-dom-tiny-skia and turbo-dom-taffy at their pins versions (one entry each; `cargo metadata --locked`
  would otherwise fail in CI);
- README's "Release **X.Y.Z**" line names it, and every README dependency snippet
  (`turbo-dom… = "X.Y"` / `{ version = "X.Y…"`) names this release's `X.Y`;
- with --tag, the tag equals `v<version>` (the publish workflow passes its tag).
"""
import argparse
import json
import re
import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
CRATES = ["turbo-dom", "turbo-dom-layout", "turbo-dom-raster", "turbo-dom-browser-env"]
READMES = ["README.md"] + [f"crates/{crate}/README.md" for crate in CRATES]
# `turbo-dom-layout = "0.8"`, `turbo-dom-browser-env = { version = "0.8", ... }`
SNIPPET = re.compile(r'\b(turbo-dom(?:-layout|-raster|-browser-env)?)\s*=\s*(?:\{\s*version\s*=\s*)?"([0-9][^"]*)"')


def manifest(path):
    return tomllib.loads((REPO / path).read_text())


def dependencies(toml):
    yield from toml.get("dependencies", {}).items()
    for target in toml.get("target", {}).values():
        yield from target.get("dependencies", {}).items()


def path_dependency_errors(where, toml, version):
    errors = []
    for name, spec in dependencies(toml):
        if isinstance(spec, dict) and "path" in spec and spec.get("package") not in {"turbo-dom-tiny-skia", "turbo-dom-taffy"} and spec.get("version") != version:
            errors.append(f'{where}: path dependency {name} needs version = "{version}"'
                          f" (has {spec.get('version')!r})")
    return errors


def lock_errors(lock_text, version, v8_version, tiny_skia_version=None, taffy_version=None):
    """Cargo.lock entries of our packages that disagree with the release versions."""
    expected = {name: version for name in ["turbo-dom-parser", *CRATES]}
    expected["turbo-dom-v8"] = v8_version
    if tiny_skia_version is not None:
        expected["turbo-dom-tiny-skia"] = tiny_skia_version
    if taffy_version is not None:
        expected["turbo-dom-taffy"] = taffy_version
    locked = {}
    for package in tomllib.loads(lock_text).get("package", []):
        if package["name"] in expected:
            locked.setdefault(package["name"], []).append(package["version"])
    errors = []
    for name, want in expected.items():
        have = locked.get(name, [])
        if have != [want]:
            errors.append(f"Cargo.lock locks {name} at {have or 'nothing'}, expected {want}")
    return errors


def snippet_errors(where, text, version):
    """README dependency snippets that do not name the release's major.minor."""
    minor = ".".join(version.split(".")[:2])
    errors = []
    for number, line in enumerate(text.splitlines(), 1):
        for name, value in SNIPPET.findall(line):
            if ".".join(value.split(".")[:2]) != minor:
                errors.append(f"{where}:{number}: {name} = \"{value}\", release is {minor}")
    return errors


def tiny_skia_errors(pins, raster, generated=None):
    errors = []
    version = pins["version"]
    for section in ("dependencies", "dev-dependencies"):
        spec = raster.get(section, {}).get("tiny-skia", {})
        if not isinstance(spec, dict) or spec.get("package") != pins["package"] or spec.get("version") != "=" + version:
            errors.append(f"raster {section}: tiny-skia must alias {pins['package']} ={version}")
    if generated is not None and (generated["package"]["name"], generated["package"]["version"], generated["lib"]["name"]) != (pins["package"], version, "tiny_skia"):
        errors.append("generated tiny-skia derivative package/version/lib identity disagrees with pins")
    return errors


def taffy_errors(pins, layout, generated=None):
    errors = []
    version = pins["version"]
    spec = layout.get("dependencies", {}).get("taffy", {})
    identity = (pins["package"], "=" + version)
    if not isinstance(spec, dict) or (spec.get("package"), spec.get("version")) != identity:
        errors.append(f"layout: taffy must alias {identity[0]} {identity[1]}")
    elif not {"detailed_layout_info", "css-unit-flex"}.issubset(spec.get("features", [])):
        errors.append("layout: taffy requires detailed_layout_info and css-unit-flex")
    if generated is not None:
        actual = (generated["package"]["name"], generated["package"]["version"], generated["lib"]["name"])
        if actual != (pins["package"], version, "taffy"):
            errors.append("generated Taffy derivative package/version/lib identity disagrees with pins")
    return errors


def css_artifact_version_errors(source, version):
    expected = re.escape(version)
    if not re.search(r"backendVersion !== ['\"]" + expected + r"['\"]", source):
        return [f"CSS artifact admission must require version {version}"]
    if f"expected ABI 1, version {version})" not in source:
        return [f"CSS artifact error must name version {version}"]
    return []


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--tag")
    args = parser.parse_args(argv)
    errors = []
    package = json.loads((REPO / "package.json").read_text())
    version = package["version"]
    errors += css_artifact_version_errors((REPO / "src/runtime/css-artifact.mjs").read_text(), version)
    lock = json.loads((REPO / "package-lock.json").read_text())
    found = {
        "package-lock.json": lock["version"],
        'package-lock.json packages[""]': lock["packages"][""]["version"],
        "Cargo.toml (turbo-dom-parser)": manifest("Cargo.toml")["package"]["version"],
    }
    errors += path_dependency_errors("Cargo.toml", manifest("Cargo.toml"), version)
    for crate in CRATES:
        toml = manifest(f"crates/{crate}/Cargo.toml")
        found[f"crates/{crate}"] = toml["package"]["version"]
        errors += path_dependency_errors(f"crates/{crate}", toml, version)
    for where, value in found.items():
        if value != version:
            errors.append(f"{where} is {value}, package.json is {version}")
    pins = json.loads((REPO / "crates/turbo-dom-v8/pins-158.json").read_text())
    v8_req = "~" + pins["version"]
    env_v8 = dict(dependencies(manifest("crates/turbo-dom-browser-env/Cargo.toml")))["v8"]
    if env_v8.get("package") != "turbo-dom-v8" or env_v8.get("version") != v8_req:
        errors.append(f"turbo-dom-browser-env must depend on turbo-dom-v8 {v8_req} (has {env_v8})")
    skia = json.loads((REPO / "crates/turbo-dom-tiny-skia/pins.json").read_text())
    generated_path = REPO / "crates/turbo-dom-tiny-skia/crate/Cargo.toml"
    generated = tomllib.loads(generated_path.read_text()) if generated_path.exists() else None
    errors += tiny_skia_errors(skia, manifest("crates/turbo-dom-raster/Cargo.toml"), generated)
    taffy = json.loads((REPO / "crates/turbo-dom-taffy/pins.json").read_text())
    taffy_path = REPO / "crates/turbo-dom-taffy/crate/Cargo.toml"
    taffy_generated = tomllib.loads(taffy_path.read_text()) if taffy_path.exists() else None
    errors += taffy_errors(taffy, manifest("crates/turbo-dom-layout/Cargo.toml"), taffy_generated)
    errors += lock_errors((REPO / "Cargo.lock").read_text(), version, pins["version"], skia["version"], taffy["version"])
    for readme in READMES:
        errors += snippet_errors(readme, (REPO / readme).read_text(), version)
    if not re.search(rf"^Release \*\*{re.escape(version)}\*\*", (REPO / "README.md").read_text(), re.M):
        errors.append(f"README.md has no 'Release **{version}**' line")
    if args.tag is not None and args.tag != f"v{version}":
        errors.append(f"tag {args.tag} does not match version {version} (expected v{version})")
    for line in errors:
        print(f"check-versions: {line}")
    if errors:
        sys.exit(1)
    print(f"check-versions: {version} everywhere (turbo-dom-v8 {pins['version']})")


if __name__ == "__main__":
    main()
