# Hardened generated VM proof

This replaces the defective v1 proof in `2570602c1`. The old capture stays intact.
A missing Event target getter could raise a module-side TypeError and falsely satisfy that proof.
Receipt model `npm-generated-vm-window-v2` rejects all v1 receipts.

The shared helper captures the real runtime Event constructor/getter and intrinsic call operations.
It requires the canonical callable getter, exact private-field getter source, and WebIDL descriptor flags.
The getter must first return null for a genuine new runtime Event. Errors from that positive control never count as proof.
Only its later rejection of an invalid receiver may supply the foreign error.
The caught error must have the genuine engine TypeError prototype and constructor. Constructor aliases reject.
The intrinsic calibration error is used only for identity checks; it is never returned as runtime evidence.

Twelve focused tests pass with no skips in each trusted mode, Chrome and spec.
The added faults delete/replace the getter, forge TypeError throws, alias the constructor, and preload a
same-source getter from a different private class before the helper captures it.
The valid-receiver check rejects that last forgery. Positive fixture recovery also passes.
Raw mode traces, original five-row npm/Rust fixtures, scheduler fault controls, and refusal outcomes are retained.
The full harness suite has 820 tests: 562 pass, zero fail, and 258 explicit integration skips.

The inventory again matches all 802 resource cells and 421 distinct resource paths.
That is resource identity, not proof of all 401 host behaviors.
The native probes are the same retained f5 artifacts described in the first audit; no native build ran.
All 16 virtual-task routes still lack per-run scheduler receipts and remain provisional.
Authored/classic/document/frame/XML hosts retain their separate audits.
The normal commit hook and its precise coverage limits are saved in the gate follow-up.
