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

The uncommitted shortcut and its raw-versus-direct engine comparison are not
yet compiled or run. This recording alone does not establish engine parity,
consumer correctness or performance.
