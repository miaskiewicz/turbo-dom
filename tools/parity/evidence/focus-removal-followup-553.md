# Focus removal follow-up: turbo-dom #587

This document preserves the original diagnosis and evidence. The subsequent
implementation and current acceptance boundaries are recorded in
[focus-removal-587-acceptance.md](focus-removal-587-acceptance.md); the source-path
description below refers to the original failing source, not the later fix.

Tracked as [turbo-dom #587](https://github.com/miaskiewicz/turbo-dom/issues/587), milestone v0.8.8. This remains an open generic DOM focus/removal parity issue. The interest-invoker
changes do not implement focused-node removal, and the evidence below does not
establish general focus, event, iframe, or downstream parity.

## Captured evidence

The independent Stable Chrome control
[`interest_blur_timing_chrome158.json`](../../../crates/turbo-dom-browser-env/src/interest_blur_timing_chrome158.json)
was captured at `2026-11-29T14:30:27.879Z`, on `darwin-arm64`, in headless
Chrome `158.0.8127.88` with V8 `15.8.62.31` and Playwright Core `1.65.1`.
Its launch flags were `--use-mock-keychain` and `--password-store=basic`.
The receipt and its persistent original
`.evidence/chrome158/interest-blur-timing/chrome-stable.json` both have SHA-256
`bb9ec2a2e01030026ebf630b23ca83f37ea1591389145ef264cb4e9cfa7d7e35`.
The Chrome executable SHA-256 was
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
The recorded source hashes are:

- [`interest_blur_timing_probe.js`](../../../scripts/interest_blur_timing_probe.js):
  `1b17eb63c9e6662e66f246ecf50024f20eb2fd76a7f3e45f9fc0dbd8c638344f`.
- [`interest_blur_timing_chrome_control.mjs`](../../../scripts/interest_blur_timing_chrome_control.mjs):
  `654714d4425ad4193e74572cfa21cd13cb3ba88b9a68d83506aacc848d2230cb`.

In the `disconnectOnly` and `retargetDisconnect` scenarios, an `interest`
listener removes the focused invoker. For both later actions—calling `blur()`
on that invoker and focusing a separate transfer button—the recorded Chrome
receipt reports one `blur` event. Before the later action, the invoker is already
reported disconnected and `document.activeElement` is the body. The receipt does
not record the exact moment the blur event fired.

The producer comparison in
`.evidence/chrome158/interest-blur-timing/engine-first.log` (SHA-256
`13d9b3affba79b69d3b0bdb3ff232626be47418626e74859e752b1193471d9db`)
reports zero blur events for all four corresponding cases. That historical log
also contains independent computed-style `interest-delay-end` differences; it is
not an acceptance receipt for subsequent edits.

## Scope of follow-up

The current generic removal paths in
[`browser_env.rs`](../../../crates/turbo-dom-browser-env/src/browser_env.rs)
remove a child or the receiver without a focused-subtree transition. Focus transfer
skips a previous active node once it is disconnected, and the `activeElement`
getter clears a detached active handle lazily. This is a source-based explanation
for the missing event; it is not proof of the correct ordering of every mutation.

Record a separate source-hashed Stable Chrome probe for direct and ancestor removal,
`removeChild`, replacement, `innerHTML`/`textContent`, same-document moves,
cross-document adoption, and shadow-tree focus. Capture `blur` and `focusout`
ordering, `relatedTarget`, connectivity and `activeElement` inside each handler,
plus a handler that removes, reinserts, or refocuses nodes. Include controls for
unfocused nodes and failed mutations. Verify the current official Stable binary
and preserve the original receipt before recording new evidence.

Implement any eventual correction in the generic DOM mutation/focus lifecycle,
after validating the mutation and with reentrancy-safe revalidation of the tree
and focus state. Cover every actual detach path supported by the new evidence;
avoid duplicate events and do not assume that moves behave like removals. Retain
the existing stale-detached-focus controls, run the applicable browser-env and
consumer gates, and report their results independently of this follow-up.
