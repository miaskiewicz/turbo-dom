The 85 source cases in `cases.json` are the evaluated `CASES` array from
`crates/turbo-dom-browser-env/src/xml_documents_probe.js`. Expected trees come
from the existing pinned Chrome 156.0.8078.47 control next to that probe.
The core test checks the probe digest stored in the browser control.

This brings browser-backed parsing checks into the native crate's own test run.
It does not replace the browser binding's tests or their serializer assertions.
