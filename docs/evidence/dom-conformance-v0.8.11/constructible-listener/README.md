# Constructed EventTarget listener guard

`results.json` SHA-256: `8c5db487e82dab47a011b5ea4a27eabd979200d9cc153df8db11600deefcb70f`.
The pinned WPT source and Chrome 158.0.8127.88 report three matching IDs.
Chrome and browser-env pass all three; npm fails the second because its path
is not empty after dispatch. The local results remain provisional.

The exact-source guard wraps only the second test's once listener in WPT
`step_func` and requires exactly one call. The original source, harness,
reporter and resource closure are pinned. Negative controls skip that listener
or pass a wrong event to it; both local hosts record the second subtest as a
failure. The probe binary is source-identified in the saved result, but its
identity with the final release build is not proven. Older unguarded reports
remain invalid.
