# Collection-record local key candidate (#300)

The local candidate borrows the isolate slot only until a rooted V8 local
key exists. It retains each JavaScript/native callback and does not coalesce
calls. This has not been accepted as a performance improvement.

Against the pinned macOS V8 SDK, the collection record tests passed 5/5; six
collection-record controls passed with the snapshot path enabled, and the
snapshot key recovery control passed separately. Their log SHA256s are
`7cc14956a5fdd8f2925e355aaa2c44ea1f2ec95362ec35172169bbc0269bf4cd`,
`4b01757bedd0a2a02494ad630116a020307ce68e891a03e0ea586d0429f0e03c`, and
`12ea768c71c240f5f8fc27a3ad997f555010b00d564d6816891cdee5de0888f6`.
The reaction-ordering and termination controls each passed against both the
original Rc-cloning implementation and the candidate; their log SHA256s are
`433f9161f7719cadea55b8be197ca19214d7040938c506ee64a598000bf0ca67` and
`517a362c00c30cb8d07d1d61051c2b29fb302724e09792c0f632d20d92a43b75`.
The full host-feature library suite passed 925 tests with six ignored (log
SHA256 `3e892558ccc56778418e3ebc8db0a63d9e74f7f1719a2d63ef1b07ef466d0ce0`),
and all-target Clippy with warnings denied passed (log SHA256
`d9fd1cfd8364adc76306c41b2bd223eefc7ab425a3a81dc7b7e889dd112e9485`).
The full host-feature snapshot suite also passed 925 with six ignored (log
SHA256 `076c2474f0817c2191a80fce42b382574c1648c8260ad81346d11d7d88ab86be`).
Logs and exact compared source copies are under `.evidence/chrome158/`.

The frozen candidate passed 18 Linux arm64 collection-related focused tests
against the pinned SDK; `.evidence/chrome158/linux-arm64-browser-env.cpMc5vra/focused.log`
has SHA256 `214a3cf1bdae8e1e123f269ceed2f587558980eed8dccc7a60ee6ddca1e1e587`.
The full Linux gate, coverage and complexity checks, and matched consumer
performance are still required. The forced reentry control exercises
local-key lifetime; it does not claim guest reentry occurs in V8 private lookup.

The matched, non-instrumented turbo-test candidate binary is preserved at
`.evidence/chrome158/downstream/turbo-test-collection-candidate`, SHA256
`9d523fc615824de84cd96479a7c75c118be9bf3e234cfc0de5373b980cbcde63`.
Its combined producer diff is `collection-combined-candidate.patch`, SHA256
`9751898f3bb1093958349d361bef0efb9a0060efa7c4f83d295ed05bc70cf330`.
This build receipt does not establish consumer correctness or speed.
