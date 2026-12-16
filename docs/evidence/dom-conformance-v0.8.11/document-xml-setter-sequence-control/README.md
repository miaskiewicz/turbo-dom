# Document XML setter sequence control

The fixed local source and collector were independently read before capture. The normal reviewed wrapper selected exact Chrome158 executable SHA/version and V8, blocked page requests, used fresh exclusive output and closed the browser. The raw record and wrapper log are retained. manifest.json binds exact source/raw/log hashes; all earlier controls remain unchanged.

Twenty rows observe two fresh factory documents through a fixed sequence: standalone true, false, true again, null, version1.0, standalone true, version1.0, rejected version1.1 and standalone false. Each stage retains actual constructor/HTMLDocument/XMLDocument brands, mixed-case element creation and namespaces, metadata, plus shallow/deep clone observations.

For this HTML source sequence, standalone true gives text/xml and false/null restores text/html. Valid version1.0 and rejected version1.1 do not change that MIME state. The XML factory remains application/xml throughout. Actual HTML/XML behavior and brands stay stable. Clones copy the observed source MIME but reset standalone false; HTML clone version resets null and XML clone version resets1.0. These separate observations do not imply a universal MIME formula based on standalone alone.

Setters are not invoked on clones in this control. Parser-created document setter sequences, object conversion and arbitrary existing MIME states remain outside scope. This is one local pinned behavior control, not a runtime change, npm parity, full XML or cross-platform certification. No release checkout changed.
