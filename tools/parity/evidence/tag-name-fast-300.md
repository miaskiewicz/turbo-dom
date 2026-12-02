# tagName control and candidate (#300)

On 2026-11-29 at 00:39 UTC, Google's
[Chrome for Testing Stable metadata](https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json)
listed mac-arm64 Chrome 158.0.8127.88, revision 1727472; the
[desktop Stable announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html)
listed .88/.89 for Mac. The pinned .88 executable and V8 15.8.62.31 were used
for this separate 24-case recording. The receipt at
`crates/turbo-dom-browser-env/src/tag_name_chrome158_0_8127_88.json` has SHA256
`b155a21976f125f6e757c608a1ea11d4289ee6c508feef19e929f131f61ae6c7`.
The collector and probe SHA256s are
`e9993e4558d3997ecf0961b799cbb1af5b76813c43bbcb8eb318718bc62e7e65` and
`b611cb2c2638fd928e0032300f9d7520f33a2428078f32a940df71ed23eb4abe`.
The log is preserved under `.evidence/chrome158/tag-name-stable-control.log`.

The uncommitted shortcut passed three focused macOS checks, including complete
raw-versus-direct comparison against the unchanged Chrome fixture, both in
ordinary and snapshot modes. Log SHA256s are
`9d1718e9879b2a5bca9996b566f265fe51049fd5c9f07ec1ff72a2b1c9c8af6d` and
`a076f744e340232409f72c292f6b66687f0842fe69fa4637c992617d8e8b4671`.
The initial fixture failed before its assertions because the parent native
document context was not entered; the next attempt failed to compile due to a
test-helper scope mistake. Both logs are retained with SHA256s
`5ae8688f47c940c0ade3be5337f87e4bfd63622dc485ca5f4f9e7ea5dc9abab4` and
`73416b325afecf337de34a0345d23cf6033ac31719c6ecffbcb1b0f19a07820f`.
The full macOS host-feature library and snapshot suites each passed 930 tests
with six ignored. Their log SHA256s are
`ed47dce0d7fd61ca5b30b93d45b68dacb13771612d802079c8080dc776634b38` and
`50c2c62a0f0f159b59f703e4dfa8238332a3743f300430f15c6fc42616c64efb`.
Strict all-target Clippy for turbo-dom and browser-env passed (log SHA256
`37fcb7c451b6a88c47a28f6ae1a1aacbf29548f4b82a2cf8b0956aa734feff5e`).
The frozen Linux arm64 candidate passed all three focused tagName checks,
including the complete Chrome control. The retained
`.evidence/chrome158/linux-arm64-browser-env.ZoW1leQ4/focused.log` SHA256 is
`4bced4edcaaddc68d93957cc20c2dac4d5cd6e9e60a63fd98787e6481f039de8`.
Full Linux, consumer correctness and performance remain outstanding.
The non-instrumented matched turbo-test build is preserved as
`.evidence/chrome158/downstream/turbo-test-tag-name-candidate`, SHA256
`63c1e691a3bd9b6a150361834ebeea62afad10cbc2d9a65b77945d541f5216ad`.
Its combined producer diff has SHA256
`f56bc15edda298c015f29d3aad046de84179ad0cb6602a1560d86d059c671a17`.
This build is not a consumer correctness or performance result.
