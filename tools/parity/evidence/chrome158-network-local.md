# Chrome 158 local transport capture

On 2026-11-28 immediately before the second successful capture, official
[Chrome for Testing channel metadata](https://googlechromelabs.github.io/chrome-for-testing/)
listed mac-arm64 Stable 158.0.8127.88, Chromium revision r1727472. The
[desktop Stable announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html)
lists 158.0.8127.88/.89 for the Mac rollout; the selected CfT binary is .88.
The executable SHA256 was `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`;
CDP reported Chrome 158.0.8127.88 and V8 15.8.62.31.

A single HTTPS GET to a local HTTP/2 endpoint was captured at 23:16:54 UTC using
the committed producer adapter and receiver from
`42ed54c33a5f73f8e4eb544e918f33ec4692ae05`. Adapter SHA256 is
`3d8daa79830419559e0c2eb744ba39cedb52a0468e93cc95f2e2d056bfc518fc`;
receiver SHA256 is `7fe15743bb224e45e4dc2e5a44bfb14beec1a8bba49f6253eefbfae02b595b74`.
The isolated, detached capture checkout was
`.worktrees/network-chrome158-capture`. No other service or consumer was
accessed. Persistent files relative to the V8 worktree are:

- `.evidence/chrome158/network-loopback-selftest/chrome-attempt5-receipt.json`:
  SHA256 `802f41f73749a5c515d637f6ef9708acbd34f1562ec0f067e0a42d7d578987fb`.
- `.evidence/chrome158/network-loopback-selftest/chrome-attempt5-wire.json`:
  SHA256 `8278e9c848125cd28456468e9ddbf2d56425f694c7c33d699a3e2658a636340e`.
- The test certificate `cert.pem` is beside the receipts. Its DER SHA256 is
  `82296a342d22b178fe86730e5d79833ddb9222c4af4926d44b8400a14f0be4d3` and
  SPKI SHA256 is `324ac1e16fb2a26fe84e2af182d2bf76d712b121e5505c3560471d8e7f98d149`.
  It is an ephemeral test-only certificate, not a trusted production CA.

The receiver saw four h2 frames and 19 decoded headers; all header values in
this scenario were captured without redaction after the narrow `no-cache`
allowlist. Chrome-side receipt validation passes. Prior successful capture
`chrome-attempt4-*` remains intact and fails comparison because the two relevant
header values were redacted. Initial `chrome-attempt1-*` through `attempt3-*`
record sandbox, resolver and response-flush failures and remain intact.
The five launch logs are `chrome-attempt{1,2,3,4,5}.log` in that directory;
their respective SHA256 values are `0faaedd52e86bec08faf661effff5f47dce2dd9ea0caf4c4f12f28cdc339688e`,
`7631f205ba40b2e749f648ba35362117d3cfe5a2ae0e4fefc0fda77f44f500ad`,
`29b8da09eff676efc9b5e6f116a549a0fae708ac230b9f392ef84aec87a76407`,
and twice the empty-log SHA256 `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`.

The process-local sandbox profile was:

```scheme
(version 1)
(allow default)
(deny network*)
(allow network-inbound (local ip "localhost:*"))
(allow network-outbound (remote ip "localhost:*"))
(allow network* (local unix-socket))
```

Local Node receiver tests passed under this profile. Browser-descendant egress
denial and possible indirect access through Unix-domain services have **not**
been independently proven; the adapter additionally records its proxy, resolver,
SPKI-exception and background-networking flags. The process sandbox is not a
system-wide network change. The exact extra Chrome flags are in the receipt:
an SPKI-only certificate exception, localhost port 9 proxy, loopback bypass,
resolver deny rule with localhost and 127.0.0.1 exclusions, and disabled
background networking. Chrome was headless, and Playwright 1.65.1 supplied its
other launch defaults. The captured headers have no authorization, proxy
authorization, cookie or set-cookie fields. Raw ClientHello data can contain
session and host identifiers and should remain private; the ephemeral private
key is not included in this note or the committed source.

This is a Chrome-only control, not a comparison with any consumer, nor proof of
full network parity. A consumer owner must supply an independently built transport
and matching identity, certificate, scenario and raw receipt. The comparator's
fixed normalization and fail-closed limits are in
[`network/README.md`](../network/README.md).
