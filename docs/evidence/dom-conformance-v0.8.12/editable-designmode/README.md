# designMode and false descendants

Decision: `designmode-editable-false`. Direct control:
`designmode-false-descendant`. Oracle:
`harness/dom-wpt/oracles/designmode-editable-false-chrome158.json`.

The HTML `isContentEditable` rule is at
https://html.spec.whatwg.org/multipage/interaction.html#dom-iscontenteditable .
It uses the editing-host definition and the linked editable-node definition at
https://w3c.github.io/editing/docs/execCommand/#editable . A false descendant is
not editable. The document's root HTML element remains an editing host when
its document has designMode enabled.

The independently recorded Chrome for Testing 158.0.8127.88 control returns
true for a false span descendant with designMode enabled. Chrome mode follows
that observation. Strict DOM mode keeps false for the descendant. A detached
node or a shadow-tree node does not acquire designMode editability merely
because its owner document has designMode enabled.

The native public getter uses live ownership and root identity. The editing
operation's memo remains scoped to each API operation. The regression covers
ancestor and child changes, IDL setters, reparenting, adoption, designMode
on/off and inline/stylesheet user-modify changes. CSS user-modify alone does
not make `isContentEditable` true in the recorded Chrome control.

This is a direct HTML editing control, not an additional DOM WPT variant.
The npm editing reflection/inheritance fixes and the two new selected WPT files
have separate tests; this control does not claim complete npm editing APIs.
