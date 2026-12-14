# Range synthetic load host

This checks an existing frozen WPT variant, `Range-cloneContents-around-shadow.html`. The npm and native adapters parse the document before running scripts and dispatch a synthetic `load` afterwards. Their pass and fail results need browser confirmation. No WPT variants are added here.

The npm, native and Chrome 158 runs report the same 25 subtest IDs and all pass. Removing the synthetic load from the native test probe produces no registered subtests, which the battery rejects. The npm and native reports use explicit source-aware host markers; the Chrome run uses Chrome for Testing 158.0.8127.88.

The native binary `/private/tmp/turbo-dom-wpt-target/debug/examples/wpt_document_probe` has SHA-256 `d8d94ec00e8e89827178356f5cf19ca8c2f92f23e7621b46f74e81dda3b41f47`. Its build source was not verified. These runs check adapter behavior only; a final release run needs a fresh source-identified build. The npm and native reports predate the final fixture hash gate, but executed the same pinned fixture and emit the same host marker. The Chrome binary SHA-256 is `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

Saved result SHA-256:

- `ranges-load-chrome-proof.json`: `6b57cd5d94aeebc9228a48b65cd1b6ff0ef63be98682ecf95ad25ce36c704802`
- `ranges-load-native-proof.json`: `945bdad2b486b0e2e31693f9e41538c77bbd9e180e78015eb4326f355c618548`
- `ranges-load-npm-proof.json`: `cc7f5642838734478e918ed66506b33e5a7692588e02564a732da61dee219750`
