# Chrome 158 local crate packaging

`package_158.py` creates a reviewable local crate artifact. It never contacts a
registry or publishes, and it does not change the release preflight guard. The
pinned `rusty_v8` source archive must be present locally; the generated crate
must first be written using `generate_158.py --write`. The output directory
must not already exist and must be outside the generated crate.

```sh
python3 crates/turbo-dom-v8/scripts/package_158.py \
  --archive /path/to/rusty_v8-548adfd54db42c670e0f3fd42211c3af109c0a73.tar.gz \
  --out /path/to/new-evidence-directory
```

The script checks the source archive and patches against `pins-158.json`,
regenerates the complete crate tree and compares every byte with the local
crate before copying it. Cargo then enumerates the package and creates the
`.crate` using `--offline --no-verify --exclude-lockfile`. The package inventory,
manifest identity, original manifest, license, native binding shim and other
packaged source bytes are checked against the regenerated tree. Output contains
`source/`, `target/package/`, `package-list.log`, `package.log` and a JSON
receipt with source identity, package hash, file count and explicit false flags
for publication, native SDK validation and Cargo's consumer verification.

`--no-verify` does **not** compile the crate, prove a platform SDK is present,
verify Deno compatibility, establish downstream acceptance or make the artifact
publishable. Do not remove the release preflight until SDK distribution,
checksums, all supported targets, actual Cargo package consumer verification
and the release route have been validated. Historical 150 packaging remains in
`release.py`; it is a separate path and must not be pointed at this candidate.

A local macOS run on 2026-11-28 produced 163 files and archive SHA256
`dab432defb5ab7ee9872e1405f73c7eb4e874278f7ea6f9a67b6847274fe82f7` against
generated tree SHA256
`1391a347cb1408b70c1beb3ec7ed4a9c6d452346c6a6ac6227686c48809d6599`. This
receipt identifies that local run, not a published crate or SDK artifact.
