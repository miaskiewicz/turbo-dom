# CustomEvent initialization controls

`initcustomevent-chrome.cjs` uses Chrome for Testing 158.0.8127.88 for
required arguments, receiver branding, type conversion, dispatch short-circuit,
recursive conversion and dispatch, guest overrides, and detail descriptor.
Source SHA-256:
`75871f206155d07a03eac31e9666d417c18f39bef3801653b7d11906774f76eb`;
output SHA-256:
`9cc7ee3aee3ea4ec2e64e2771207a9216ddc1f9c4b9a0a3acca489840d51f682`.
The Chrome executable SHA-256 is
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

The npm `dom/events/CustomEvent.html` output in `npm-wpt-result.json`
(SHA-256 `b29dc8ae5fa7bda4dd2505ab5168370a470dd10e5768949e783bb1a56789a4d5`)
still has one failed case: missing type now throws TypeError, but the split VM
host compares it with a different realm's TypeError constructor. The result
remains provisional. This is not a claimed WPT pass. The run used base
`defb217e5` plus the uncommitted JS change.

Eight paired Node runs compared exact archived `defb217e5` to this WIP. Each
round constructed 100,000 CustomEvents and read detail. Median per-process
medians were 35.59 ms base and 35.66 ms WIP; per-run ratios were 0.954–1.160.
Raw samples are in `paired-perf.json` (SHA-256
`3db62ebb846aa79bdbb2a1c131727d20bb2776389e8b085634deb5088b37bfb4`). The
noisy sample does not establish a general performance bound. Other Event
constructor and host-realm behavior is outside this scoped change.

The npm coverage command returned success with 1,793 passes, one skip and no
failures. It reported 100% lines/functions and 97.01% branches against the
configured 97.3% threshold. Native parser and combined addon used for the gate
were built at `a43ca62d3`; the tracked Rust build inputs match the `defb217e5`
base.

At clean rebased commit `6be865663`, the same WPT output was reproduced with
unchanged SHA-256, including its split-realm failure. The full npm gate returned
success with 1,793 passes, one skip and no failures; it reported 97.01% branches
against the configured 97.3% threshold. The addon build inputs still match
`a43ca62d3`.
