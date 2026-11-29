# Selector receiver follow-up (#553)

On 2026-11-29 at 01:32 UTC,
[Chrome for Testing Stable metadata](https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json)
listed mac-arm64 Chrome 158.0.8127.88 / r1727472; the
[desktop announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html)
listed .88/.89 for Mac. The exact pinned .88 executable reported V8
15.8.62.31. The independently recorded receipt is
`crates/turbo-dom-browser-env/src/selector_receivers_chrome158.json`, SHA256
`c720d51c9742315f89fbd74f827eaa2cf033f26b973716fe4ed69fa903dec8e0`.
The probe and collector SHA256s are
`258bb20ca416b723a762cd08cccb58124bfeb4954882cc489466bde85f33066f` and
`d18464c7d5dfb8b578256665adfbfc1ddc60271343b2d0dfd23ab6946e472729`.

The first engine comparison found pre-existing differences in Symbol error
messages for fragment and shadow selector calls, and in an Element query method
borrowed on a shadow root. Its log SHA256 is
`56a6350a18425063b39693d7b03a98f6458809940e92f10bcf3c958d3a2c6e87`.
No expected values were changed. A candidate fix passed the complete control;
its log SHA256 is `b4a81bf1ee77307c82ab55467bd3aad680c00e30b2eb943488992bb2f74be4aa`.
The subsequent owner-specific native callback avoids that extra Element callback
and passed the complete Chrome control (log SHA256
`f077f5d284b456576ca1a0abee75f7485b65870fb673b5973c79f62bd0542016`).
The selector, private-native and key-order filtered suites passed 32, 13 and 8
tests respectively; their log SHA256s are
`371acc36997276372348ee3200df23ce447253b6fc8e490b339e7c50039af9ca`,
`7a812b53331c0b7bc5ddb28f31271e7751c98275ae3c2e3e3d0d56b05ec9a2dc` and
`1b07b4b7640df264aca99c01cc789cde5e10c1ef2afe1eb182e232b8d29821eb`.
The full macOS host-feature and snapshot suites each passed 933 tests with six
ignored. Their log SHA256s are
`26d1bb8efd5ddc90f0baba7795d640792283cf47a92ff394ec047e6f69fd9c86` and
`c6a59cfd7a0f0be9944a05dc5e2fcbfecb018ae1e0904f2c9a62f20b7c1edd3f`.
Strict all-target Clippy for turbo-dom and browser-env passed (log SHA256
`9cef699b3d20be6bb1e7bb20be73e5f071242e0f8cffde0c1bdfb8a930c10290`).
The frozen Linux arm64 candidate passed the complete Chrome receiver control;
`.evidence/chrome158/linux-arm64-browser-env.5Ts2CQKP/focused.log` SHA256 is
`8db3ab3a52d759f284e279beb496fa38e8c8efa5bc75fa3d78a995855938c0dc`.
The full frozen Linux suite passed 932 tests with six ignored in 506.19 seconds;
its `full.log` in that directory has SHA256
`0001df6e13246d692324c57528c0e71dba45fb8001028d109311be194507ea45`.
Consumer performance remains under review.
The matched non-instrumented turbo-test candidate is preserved as
`.evidence/chrome158/downstream/turbo-test-receiver-candidate`, SHA256
`f72323107a6f18b08e959ea5d2eb077a540f8ed48792224a5051c9f69f4fb146`.
Its combined source diff has SHA256
`17e3b6ac1a82afeec5e551734ce81e86fdffb299df65c1ce77ce34c93d23a557`.
This is a build receipt, not a consumer correctness or speed result.
The same binary subsequently passed the actual UI project suite with `--jobs 1`:
485 files and 7,526 tests passed. The retained
`.evidence/chrome158/downstream/ui-receiver-candidate-full.log` SHA256 is
`fc9501cf719309f94b68449822d033d9ebc1490a37747c9e0d5f8c01f5f646ac`.
The same binary also passed the actual payroll suite with `--jobs 1`: 2,360
files and 38,445 tests passed, with one test skipped. Its retained
`.evidence/chrome158/downstream/payroll-receiver-candidate-full.log` SHA256 is
`427fb535ec9b33233c7820f01da0c2fc6d4d39de35a7113d1472e5badbf2ffe5`.
Matched performance comparisons remain separate.

An additional snapshot privacy/cross-realm control revealed that the native
fragment callback's public function name was still its private bootstrap key.
The key itself was absent from the tested nodes and prototypes. Correcting the
name without an extra callback made the snapshot control pass (log SHA256
`d02b71491f99eb702f6bde594ce265930a466734e89b5f7b21ff5808263af05e`), and the
full Chrome receiver control still passed. The initial compile/setup failures
and descriptor diagnostic are retained as `selector-receiver-snapshot-regression*.log`.
The earlier full suites, Linux and consumer runs predate this name correction;
they do not establish final-graph acceptance.
