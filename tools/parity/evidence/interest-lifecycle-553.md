# Interest lifecycle controls (#553)

Independent Stable Chrome 158.0.8127.88 controls are preserved as
`interest_transition_poison_*` and `interest_show_reentry_*` beside the
browser-env sources and reusable scripts. Their recorded receipt SHA-256s are
`b252a71a81e29adb78d0413b8d8cc99e61457e86c02f802ef06a9fd17737fc4a` and
`3261d12565eb91f6b7318ab86b3bed73a33816159515634c3b9ef656336a376c`.
Both include positive feature and event controls; the transition probe also
verifies the array customization controls are effective.

The first engine comparison recorded seven differences (log SHA-256
`e58738620ea8cd1914196710c15cba0bbd249be0130f3e4e27943b36d3b45eaa`).
The candidate uses own-index writes for the focus chain and computed style
dependencies and preserves the Chrome-observed source, target and popover
behavior when an interest handler changes the relationship. The full transition
comparison then passed (log SHA-256
`d94a8fd5596ca1251fbf701334b103053aad2207a69efbb589e78211a82244ea`).
The five-case reentry comparator initially failed in post-blur states (log
`4e3bfce171ba77043b044c2e816553645e8210eb5a2046d19d67231aa6e31f0e`);
a separate Chrome timing control showed that a stale relationship does not
fire `loseinterest` even after 1500ms. The corrected five-case comparison passed
(log `1e4d85589dadefcc36869d9b7e1942a033b4d96c006e2904d1155f9810a0f5f1`).
The six interest-focused tests passed in normal and snapshot startup (logs
`b1da38ef8f829a632126c9562478d822e08f5dda6f0207cb5efc599f210c28c0` and
`c2af1fa73d5dfe3f68fb88a88bfd843b0948f7243a2f6e3b91e8b0871354d0b5`).

The timing control also revealed missing generic blur dispatch on focused-node
removal. That separate behavior is tracked as [#587](https://github.com/miaskiewicz/turbo-dom/issues/587)
in milestone v0.8.8 and documented in `focus-removal-followup-553.md`.
The recorded timing probe uses real Chrome timers; the engine harness uses a
virtual clock, so these results establish the recorded event/state behavior,
not wall-clock timing equivalence. Do not claim general focus or iframe parity.

These changes postdate the previously green Linux full suite. Re-run final-source
platform, snapshot, coverage, consumer, and performance gates after integration.

After setting the Chrome-observed `normal` initial values for both interest
delay longhands, the six interest controls passed again on snapshot startup
(log SHA256 `68b3917a0e24f49a669236a99c683b938230230b47f3938146044e03024fee74`).
The 20 computed-default controls and strict browser-env Clippy gate also passed.
