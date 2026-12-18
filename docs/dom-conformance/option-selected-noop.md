# Unchanged option selectedness

This decision applies to the npm runtime. `chrome-158` follows the independently
recorded Chrome 158.0.8127.88 control. `spec` follows the HTML Standard
[`selected` setter](https://html.spec.whatwg.org/multipage/form-elements.html#dom-option-selected):
it always sets option dirtiness and resets the parent select's selectedness.

Chrome returns early when the requested boolean equals the existing selectedness.
The distinction is visible without user interaction:

| Sequence in a single select with two options | Chrome 158 | Spec |
| --- | --- | --- |
| Clear `selectedIndex`, then assign `false` to the unselected second option | Remains empty | Selects first option |
| Assign `false` to the unselected second option, then set its `defaultSelected` true | Selects second option | First remains selected |

The `option-selected-noop` profile decision keeps those behaviors separate.
The independent control is `test/fixtures/select-state-probe.js`, collected by
`scripts/select-state-chrome-control.mjs`; its source hash and browser executable
hash are retained in `harness/dom-wpt/oracles/select-state-chrome158.json`.

Both modes preserve a deliberately empty selection from the select's value/index
setters across unrelated attribute/tree mutations. Option insertion/removal and
selection-related attribute changes restart normal default selection. Required
validation uses the same private selectedness computation as option getters.
