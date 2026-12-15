# Generated VM intrinsic proof v3

This supersedes the v1 missing-getter proof and the v2 incomplete constructor-alias check.
Their captures stay intact. The genuine getter error in v2 was real; its claimed alias refusal was incomplete.
Model `npm-generated-vm-window-v3` refuses both older receipts.

The shared runtime helper requires the canonical private getter and WebIDL flags.
A real Event must pass its valid-receiver check before an invalid receiver supplies an error.
The constructor must be callable, correlate with the engine-created TypeError prototype, and have native constructor source.
Joint foreign aliases, proxy/script constructors, missing constructor data, forged getters, and same-source private getters reject.
Native TypeError source format was checked on local Node 18, 22, and 26.
The VM witness separately anchors its engine TypeError and checks the public constructor and foreign error prototype.
It does not use instanceof. A Node-to-VM alias hidden with Symbol.hasInstance is rejected.
No intrinsic is aliased by the adapter.

Thirteen focused tests pass with no skips in each trusted mode. Raw controls and actual mode traces are saved.
The original five-row npm and Rust fixture observations, real failure delivery, and virtual scheduler controls remain bounded.
The harness suite has 821 tests: 562 pass, zero fail, and 259 explicit integration skips.
The inventory matches 802 retained resource cells and 421 distinct paths. Resource matches do not establish behavior.
The native artifact/current-template limits from the first capture remain unchanged; no native build ran.
All 16 virtual-task routes still lack per-run scheduler receipts and remain provisional.
Authored/classic/document/frame/XML hosts keep their separate audits. No full401 behavior or browser-global parity certificate is claimed.
The final normal gate and integer coverage audit are in the gate follow-up.
