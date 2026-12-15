# Range classic parser tail

Five pinned Range fixtures end with a script followed by one LF. Chrome for Testing 158 runs the final script before parsing that LF. The saved control observes 10 body children during that script, then 11 at load, with the Promise checkpoint before the tail mutation observer. The frozen 9a5 native probe saw 11 during the script. The patched local probe sees 10. The JSON files pin the collectors, Chrome executable, native executables and exact fixture resources; the local candidate probe was an incremental build, so its binary hash alone does not establish source identity.

Only those five exact fixture and helper closures request the deferred LF. The probe captures the parser body and DOM methods before fixture code, restores the LF after the script checkpoint, and checks delivery before load. If the body is removed, replaced or moved, the run fails closed. Reports lacking the new tail proof are uncomparable, including old reports; saved reports are not rewritten. The worker tests detect early, missing and duplicate insertion and reject old probes. The compressed five-run evidence contains 33,902 passing rows; their ordered names, statuses and resource hashes match the frozen 9a5 Chrome report. This comparison does not certify the host.

This fixes one observed boundary. Earlier parser-script timing, suppressed reporter output, navigation and full classic-host fidelity remain unproven. All five cases remain provisional.

Set `WPT_CHECKOUT` and `WPT_CLASSIC_PROBE` to run `node --test harness/dom-wpt/range-tail-classic.test.mjs`. The native comparison also needs `WPT_OLD_CLASSIC_PROBE`. The Chrome collector uses local Playwright and binary paths.
