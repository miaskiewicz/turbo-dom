# getAttribute first-match candidate (#300)

The uncommitted candidate searches an existing ordered attribute overlay before
constructing an attribute record. The original materialization path remains for
nodes without an overlay, and DOMString conversion still occurs before lookup.
No consumer performance benefit has been established.

On 2026-11-29 at 00:22 UTC, Google's
[Chrome for Testing Stable metadata](https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json)
listed mac-arm64 Chrome 158.0.8127.88, revision 1727472. The
[desktop Stable announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html)
listed .88/.89 for Mac. The independently verified .88 executable was used;
the recorded runtime identified V8 15.8.62.31. The six-group receipt is
`crates/turbo-dom-browser-env/src/get_attribute_chrome158_0_8127_88.json`,
SHA256 `938a7326ddc50717f44631a5f9357d922c13943e23966b982f1a38d6f43b7b1c`.
The source-hashed probe is `scripts/get-attribute-stable-probe.js`, SHA256
`4741387fbf7dc3b74261d1a392c1dc0530287b839dbd169fc53bee6fe899113b`.
The original collector remains under `.evidence/chrome158/downstream/` with
SHA256 `7b6af9599dab29551e5c34037105fabbd847a4c5a9ef69525c9585cef54c2db4`;
the reusable tracked collector has adjusted paths and SHA256
`c85d663c1a7aa430acedad89b56a3b3c087b9856cb0f73a035d29fa984d4bd2c`.

Both the original path and candidate matched the complete Chrome probe on the
actual macOS V8-backed browser environment. Their log SHA256s are
`aeeaeff0420a81728042180d96b47c6365fb739021c57454477abb67fa430eac` and
`f56a3888ea09131047bc3b3c664916c9e566cbbddfdebde7023599f25a06da08`.
The focused candidate control passed (SHA256
`7461225848f0b4d7a7a5a0ae291a8e52a18b91967a45ebe497587f6bf6c2818d`), as did
the direct tree differential test (SHA256
`c17766d1443314c7c8c3bf0f6e9e344ef01f0d0686d93160b89953a9b425daee`).
The tree test includes UTF-16 names and values, namespace ordering and attached
attribute lifecycle. Full suites, Linux, coverage, complexity and measured
consumer performance remain separate gates. The full `turbo-dom` package test
command passed 595 tests with nine ignored across 92 result sections; its log
SHA256 is `118863b2ff46267b64f20430064b0cab4f28b9905e5a11899fd2c81a07c8aa09`.
The full host-feature browser-environment suite passed 927 with six ignored
(log SHA256 `fb4ce4da60249517e91112823a0ad3c51b65fcfce7aeaad0dd2ed8c9d3599f1d`).
The full host-feature snapshot suite also passed 927 with six ignored (log
SHA256 `2ad6ba5e4020eadb0f929b66c4b36d8783eb1985f540f7b2b8e2e3ca289e03b4`).
Strict Clippy for both packages passed on its second retry (log SHA256
`4c4d491a8cafd809ca41853a6a93f958f9655c23f91c7595e293b8f5899497b1`), after
two pre-existing empty-assertion style warnings were corrected for the current
toolchain. The failed logs are retained with SHA256s
`22217ade397c6dd2fe3d455f58f3dfcd11605eee1f3976e2163876d5d895bf94` and
`843254bd3846212f009f6bc684edc991b164e63616cff1b3267f22cabfb4e366`.
The matched non-instrumented turbo-test candidate is preserved at
`.evidence/chrome158/downstream/turbo-test-attribute-candidate`, SHA256
`3d628b8cdb16c5adb6e7db7aa7c4d82387763c35910e39f9d1a38844b4118681`.
Its combined producer diff has SHA256
`a53e7fbce6b8446c87b89318b861beddfe48f723ff9c2728b0c95c8316975c30`.
This is a build receipt, not a consumer pass or performance result.
The frozen combined candidate passed both Linux arm64 focused getAttribute
controls against the local SDK, including the full Chrome fixture comparison;
`.evidence/chrome158/linux-arm64-browser-env.WOH6JOPJ/focused.log` SHA256 is
`ed1b1bd79e97cd6f43a501f591ca30013c5aeea5c60c0f4b4e4c7fb25094aac5`.
The full frozen Linux browser-environment suite passed 926 with six ignored
in 545.05 seconds. Its `full.log` in the same directory has SHA256
`89e467fec4859c54b400c62db669001a66d50bbb71bc69fc8b6594aaec12ca75`.
The later tagName candidate was not included in that frozen source.
