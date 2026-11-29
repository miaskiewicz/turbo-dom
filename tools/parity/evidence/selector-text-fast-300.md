# Selector argument candidate (#300)

The uncommitted candidate retains an owned reference to cached selector facts
and borrows its scalar text when no pseudo-state rewrite is needed. It preserves
the existing UTF-16 units and conversion order. No speedup has been established.

The focused reentrant conversion and dynamic-state control passed on macOS in
ordinary and snapshot modes, with log SHA256s
`9b351a834f1e7c294589ca52c76b4df575e822973db203483093c31e01897cb4` and
`0dc282b70ff48de46ef99eb2c33000537a48d2d2334ab63024003ed2b64a51eb`.
Thirty selector-filtered host-feature library tests passed; the log SHA256 is
`ebf271e6bdcb52f94ec7c3da76c2b48563b739caed070b27e4361b611731e319`.
The full macOS host-feature suite and snapshot suite each passed 931 tests with
six ignored before the later Chrome parity fix; their log SHA256s are
`1e7bc9d1681098858aa28b917fa8de915fee4285dc1150d65e3a72d067fa8a63` and
`6fcdd92720f47a3be40332c244f072cbfbb7fc7c14195fcfd870fa92750c75fd`.

On 2026-11-29 at 01:17 UTC, Google's
[Chrome for Testing Stable metadata](https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json)
listed mac-arm64 158.0.8127.88 / r1727472; the
[desktop announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html)
listed .88/.89 for Mac. The pinned .88 executable reported V8 15.8.62.31. The
six-API control receipt has SHA256
`b7841c0e80ed206b81390fd31f7ff1098de9a2adb6e93d3b663299bf5d2f2e42`.
The probe and collector SHA256s are
`6ab743a93652943e1d51ec65a455729643b35f0f39c737a64d47a7d7f4400f64` and
`3e68fa5312070a59b0c61a61ce7eb1373427d0b13d31531bc4dcce93207cc10f`.

The original and candidate both differed from Chrome on the Symbol conversion
message for all six APIs; logs have SHA256s
`70201dbdb727a432cd1287f5fd40143a6c4bc6405df26d9da02afea7ad3d36e2` and
`6e697484971d0d43396e79fb2c810fc497ccaeabba27d80a3e74aba9fc0ddd1f`.
The observed public message was corrected without changing the control. The
complete Chrome probe and existing private-native hostile-call control now pass;
their log SHA256s are `b7202f378e175fff85112e4bd9a874ebb463677e2454d1805f2682f59f5949db`
and `5ea27c7b2544218deaa14827af990ce7c5d6387c2b8b12364d131661ffcb8286`.
Intermediate failed logs remain under `.evidence/chrome158/`. After the fix, the
full macOS host-feature and snapshot suites each passed 932 tests with six ignored;
their SHA256s are `fdb1e04200e366943d65cf0432ba211a35ab07e2dc9db7aeb4a1a306b031b988`
and `80f9a744118194d6b2eefd1d7996f717d45f709d72377ef62975a7a4a1b1c2c0`.
Strict all-target Clippy for both packages passed (SHA256
`b4c69506047dd397ec83b46f5f5ce3d5c0b88a3e56ac7a4ecc6a5dce1eb139b2`). Linux,
coverage, complexity and consumer performance remain open.
The frozen Linux arm64 candidate passed the full six-API Chrome comparison;
`.evidence/chrome158/linux-arm64-browser-env.qk84maOT/focused.log` SHA256 is
`4fe86588f74bbe69f9419376f0eac4ba492f24d34dee1e422b0060ef4b1690f0`.
The full Linux suite remains open.
The matched non-instrumented turbo-test candidate is preserved at
`.evidence/chrome158/downstream/turbo-test-selector-candidate`, SHA256
`ecb9f065adfe3dd59d4229fbd34d95d7b482ecfbfe68627971bf62af3882e7ff`.
Its combined producer diff has SHA256
`70b0387c8faf07e6d48887b3a033ca0f9babc7b31eb8ce57fdf6c68e394dbc24`.
The build alone does not establish consumer correctness or speed.
