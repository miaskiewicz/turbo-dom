# Range classic URL and opener control

The five source-pinned Range fixtures use a synthetic `http://wpt.test` URL matching their fixture path. Before guest scripts, the probe seeds the existing native document URL, Location and history state, then installs a managed Window with a null opener. The v4 proof binds each source to its own URL. Older reports and v4 reports with missing or wrong origins cannot satisfy this proof.

`chrome-control.cjs` and `chrome-158.json` pin the Chrome control and binary hash. The control checks URL, origin, relative links, document clones, history, base elements and opener behavior. `five-runs.json.gz` saves the five real-worker runs: all 33,902 ordered names and statuses match the archived 9a5 Chrome report, with the same resource hashes. The candidate probe is an incremental build; its hash identifies the binary but does not independently prove its source identity.

This is provisional host evidence. The setup does not prove networking, origin security, navigation, full parser timing or general frame behavior. Snapshot restore before seeding is tested; snapshot after seeding is not supported by this proof. Boundary guards check the captured document, URL, base and opener at script and lifecycle boundaries, not all intermediate page behavior. Failed setup must discard the context.
