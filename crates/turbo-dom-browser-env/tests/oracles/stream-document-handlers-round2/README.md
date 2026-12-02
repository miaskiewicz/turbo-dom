# Document stream handler-slot regression

The fresh Stable Chrome control rechecks official channel metadata and records a
created Document whose `onreadystatechange` handler is set before `open()`. Open
must erase the IDL slot, and assignment after open must install a fresh listener.
Chrome returns `[true, 2, "complete"]` after writing and closing the stream.

The native causal RED returned `[false, 0, "complete"]`: native listener cleanup
removed the callback but retained the private Document handler-map entry. The
following assignment replaced the retained value without registering a listener.
The fix retires that private map when the existing stream cleanup visits a
Document. The inverse test keeps another created Document's callback active.

The collector and probe are pinned by the JSON receipt. No new SDK was built.

A follow-up hostile control (`probe-extra.js`, `chrome158-hostile.json`) poisons
`Object.prototype.handlers` after installing the initial handler. Merely deleting
the private map exposed that inherited accessor after open; native returned
`[false, 0, "loading", 1, "inherited handlers read"]`, while Chrome returned
`[true, 2, "complete", 0, null]`. Cleanup now uses captured `defineProperty` with a
null-prototype descriptor to retain an own undefined slot. Additional native
inverses poison inherited descriptor `get`/`set` fields and replace the public
`Object.defineProperty`, while explicit authored use still sees the replacement.
Both original control files and their bytes remain unchanged.
