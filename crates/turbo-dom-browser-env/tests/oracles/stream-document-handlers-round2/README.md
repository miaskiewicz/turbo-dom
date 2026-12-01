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
