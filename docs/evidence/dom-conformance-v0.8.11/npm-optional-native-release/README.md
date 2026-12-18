# Optional native release audit

The atomic collection pipeline `e40d9e8f9` contains its committed inventory, builder/helper, package allowlist, CI build/test/upload and strict publish/resume assembly. `ce585a280` adds the separate Promise compatibility guard. Neither preparation is proof that remote release CI ran or that publication is approved.

The qualified collection family remains Darwin arm64, Node26.11.0, ABI147, V8 14.6.202.34-node.37, pointer compression0 and sandbox0. The builder now selects Xcode or Command Line Tools through xcrun, preserves the clang++ driver, checks the matching Node header deployment target and encodes macOS13.5. Its actual Mach-O minimum is13.5, not the current SDK27.2. Older OS execution remains unverified. Promise still prepares its existing four-target ABI147 family; no foreign target was executed here.

ABI147 Promise admission now checks the two recorded build flags before loading V8-dependent code. Unsupported or unknown values fail closed. The build uses its actual Node process configuration; typed inventory/receipt fields bind0/0. C++ source and native API are unchanged. This check is not certification of arbitrary custom Node configurations. Older ABI fallback does not query these new flags.

Actual local builds produce collection `644e213...b71b1` and Promise `c08ec9e...345fc`; full hashes and source-bound receipts are in the packet. Both local artifact checkers pass. The Promise full-inventory checker rejects the incomplete local assembly, as required. Its Linux/Windows builds, libc checks and complete artifact assembly remain release blockers.

The final tar contains178 files. Every tar member byte matches the actual npm pack inventory and its worktree source, including automatically included crate manifests, licenses and READMEs. The imported builder helper, inventories, source and receipts are present. Three offline installs provide six runtime cases across actual Node18.20.8,22.23.3 and26.11.0 × native/WASM. Runtime import, package require and installed reporter cleanup work. Native Node26 has default Observable; Node18/22 retain the unavailable fallback. Fresh WASM environment creation loads no native modules. Explicit later capability probes, native CJS APIs and default native installer calls are separate operations.

Installed missing-file controls cover a missing Promise payload, a missing collection payload and both missing. Native DOM remains usable, the JS collection fallback is genuine, and explicit requests retain their existing failure contracts: Promise uses NotSupportedError; collection uses Error with “Native collection backend unavailable”. No installer downloads or compiles native hosts.

With the fresh Promise payload, all14 original production Observable variants still pass in each profile:86 assertions per mode. The normal required commit hook passes2543 tests:2534 pass,0 fail,7 skips and2 pre-existing TODOs. Lines/functions reach100%; the exact integer branch audit clears97.3%. All500 raw coverage profile hashes are retained; the full raw files stay local. The actual required native collection/Promise focused run passes35 tests without skips.

Rejected observations remain separate: the first manual staging missed six automatic npm metadata files, the first missing-collection probe guessed the wrong Error type, and the original direct compiler inherited a27.2 minimum. Their bytes are not relabeled as final proof. No remote CI, publish, tag, full401 rerun, foreign execution or full DOM parity is claimed.

Run `node verify.mjs` for closed-packet integrity and bounded semantic checks; add `--source` only when this checkout should match the recorded source anchor.
