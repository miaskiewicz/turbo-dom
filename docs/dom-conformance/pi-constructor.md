# ProcessingInstruction constructor

The `pi-constructor` decision controls the DOM ProcessingInstruction constructor
at https://dom.spec.whatwg.org/#interface-processinginstruction. Current DOM IDL
has one required target and optional data. The spec profile creates a genuine
ProcessingInstruction in the constructor's Window document, with the same name
and data validation as Document.createProcessingInstruction().

Pinned Chrome 158.0.8127.88 exposes an illegal constructor of length zero.
The Chrome profile retains that observed behavior. The exact direct control
`pi-constructor`, collector hash and executable hash are recorded in
`harness/dom-wpt/oracles/webidl-shape-chrome-158.json`. The focused runtime test
checks both profiles and the resulting node's real private state.

The same control records Document.prototype's actual unscopables. Chrome has
append, prepend, replaceChildren and fullscreen. The sampled DOM IDL expects
only its DOM members; its failure for Chrome's extra fullscreen entry is not
proof of a Chrome standard deviation. This runtime exposes its supported DOM
members and does not invent the fullscreen API to reproduce that assertion.
