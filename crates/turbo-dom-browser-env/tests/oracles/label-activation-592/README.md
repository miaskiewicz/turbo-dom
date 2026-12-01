# Label activation, turbo-dom #592

The npm regression in `test/label-activation.test.mjs` runs this exact probe and
compares all 28 cases with the recorded Chrome Stable result. It also checks the
probe, case-list and collector hashes against the receipt. The collector verifies
fresh official Stable metadata, the reviewed executable hash, and CDP Chrome/V8
identity before recording. All pages are local and network requests are blocked.

The control covers wrapping/explicit labels, nested text, direct control clicks,
nonbubbling and generic events, cancellation, disabled controls/fieldsets,
interactive descendants, listener removal/retargeting, stopPropagation, nested
click(), focus and a focus listener disabling the control before forwarding.

The native browser-env source already selects one activation target before
listeners (`begin_click_activation` and `html_invokers::activation_target`). Its
`html_invokers.js` label activation guards interactive/control descendants,
checks disabled state and focuses before forwarding; `synthetic_click` rechecks
disabled state after focus callbacks and has a private click-in-progress guard.
No native production gap was demonstrated by the source audit, so this fix changes
only the npm runtime. This receipt is Chrome/npm evidence, not a new native test
execution or a claim of complete activation parity.

Record with the repository wrapper, an explicit reviewed `CHROME_EXECUTABLE`,
`BIOME_BIN` and `PLAYWRIGHT_CORE`:

```sh
bash scripts/agent/record-chrome-control.sh \
  crates/turbo-dom-browser-env/tests/oracles/label-activation-592/collect.mjs \
  /absolute/path/to/new-control.json
```
