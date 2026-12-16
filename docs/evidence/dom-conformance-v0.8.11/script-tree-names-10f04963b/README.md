# Script-tree Window named access evidence

Tested source: `10f04963bf0baa909303b2edf86b68503107c92a`.
Merged release source at packaging: `26d4d241eaae9f17c244676a7179f4fe7eeb6bce`.
The five source files listed in `manifest.json` match the tested commit and the
merged checkout. This packet is a focused check of the harness-only fix. It is
not a fresh full451 run on the merged release.

The native runtime and npm addons were reused from the controlled build at
`02b4cee6be72733ee91cfaa4b91f42475ae43fba`; this fix changes no runtime or native
code. The manifest records their hashes and capture paths. The original build
and full-suite evidence remain in [next50-02b4cee6b](../next50-02b4cee6b/README.md).
Chrome was `158.0.8127.88`; WPT was pinned at
`e4262470e942d456c363f674c6b5eec749845aca`. No binary is stored in this packet.

The two pinned sources retain seven original assertions: one in
`remove-next-sibling-during-replace-with.html` and six in
`remove-unscopable.html`. Each host/profile lane passed all seven, with the same
original names and source/helper resource hashes as Chrome. Ten raw case
reports contain 35 original PASS observations and zero raw failures. npm and
Rust were each run with `chrome-158` and `spec`; Chrome has one profile.

`raw/` preserves every final worker stdout JSON and outer stderr file byte for
byte, plus the original capture manifest and the negative-control test log.
Empty outer stderr files are retained. The native worker does not forward the
inner probe's stderr into these packets; its requested profile is recorded by
the capture command, not by a separate per-packet native mode receipt. This is
local, controlled evidence, not an independent or hermetic attestation.
`capture-runner.mjs` is the exact historical script used for these final ten
runs. Its absolute paths describe that session; do not treat them as portable
setup instructions. `negative-controls-command.json` records the separate final
test command, its environment and exit status.

All ten focused tests passed with zero skips. They check live rename, removal,
reinsertion, duplicate-name collections and assignment/reset; reject own and
prototype collisions, missing and duplicate IDs; reject forged npm
Window/document pairs without invoking proxy traps; and reject missing or wrong
provider receipts. Native and Chrome controls include a prototype data property
that holds the same element, as well as an accessor collision. The raw worker
reports retain canonical assertion receipts. The focused source tests retain
the original script-boundary checks.

The named fixture now uses genuine inherited Window named properties in Rust;
the adapter checks them without installing fixture globals. npm's separate Node
global delegates reads and writes to the genuine runtime Window after private
Window/document ownership and collision checks. Only the pinned `container` and
`target` bridge is covered. The separate Node global still does not model
WindowProxy `has` or `delete` behavior. The six unscopable rows use neither named
alias. This fixes the earlier fixture-ID-getter gap; it does not claim complete
Window named-property conformance or expand the old full-suite evidence.

Run `node verify.mjs` in this directory to check raw/support file hashes, the
historical source hashes, the exact source and lane sets, resource and original
name/status equality, canonical assertion receipts, provider fields and totals.
It performs no browser or native execution and cannot establish producer trust.
