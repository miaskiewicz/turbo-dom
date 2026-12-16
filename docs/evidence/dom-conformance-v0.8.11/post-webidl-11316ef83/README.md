# Interim post-WebIDL diagnostic

Tested source: `11316ef830a6d770f597691ee71891b64a3e3ecd`. This is a failed interim npm diagnostic, not final release proof. The later guard fix is absent.

All five lanes used the same 451 sources. Chrome and Rust Chrome mode each recorded 52,218 raw passes and 319 raw failures. Rust strict mode recorded 52,345 passes and 192 reviewed expected WPT/current-standard conflict failures, with no unexpected failures.

Both npm profiles completed 448 sources and retained three prefixture harness errors: `owned-global private identity failed`. These affect event-global-set-before-handleEvent-lookup, EventListener-handleEvent-not-callable-after-caught-exception, and window-extends-event-target. npm Chrome mode recorded 52,214 passes and 317 failures. npm strict mode recorded 52,339 passes and 192 expected failures; its acceptance is false due to harness errors. No timeouts or unsupported outcomes occurred.

The added 50 sources completed in every lane: 5,489 passes, zero failures or harness errors. Of Chrome's 319 failures, 192 have exact reviewed conflict classifications; the remaining 127 are other raw WPT failures pending per-case standards review. Raw messages remain intact, including one historical loopback-port message mismatch.

Run `node verify.mjs` to check packet/file hashes, reports against journals, selection, counts, and failed npm acceptance. This verifies consistency, not a browser rerun or independent producer attestation. Binaries and SDK archives are excluded; their build hashes and commands are retained. The isolated target used a copy-on-write prior cache and two build jobs; this was not a cold build.

Adapters retain scoped qualification. Frame hosts cover first static same-origin fixture navigation, not general iframe reloads. VM named-property bridges do not establish full WindowProxy has/delete semantics. No normative DOM coverage percentage is claimed.
