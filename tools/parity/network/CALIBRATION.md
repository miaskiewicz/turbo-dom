# Chrome transport comparator calibration (design only)

The comparator remains strict. The following observations are from two preserved
Chrome-for-Testing Stable 158.0.8127.88 mac-arm64 loopback wire receipts, not a
consumer run: `chrome-attempt4-wire.json` SHA256
`2821ad9cb72ff83a028b082325497ca951874958aacb0122a04493477a1d49df` and
`chrome-attempt5-wire.json` SHA256
`8278e9c848125cd28456468e9ddbf2d56425f694c7c33d699a3e2658a636340e`
in `.evidence/chrome158/network-loopback-selftest/`. Their ordered h2 frame
metadata matched; normalized cipher list, session-ID length and extension-ID
multiset matched. Their extension order differed, as did the opaque bytes for
extension 65037. Capture 4 redacts two headers and used a different receiver
source hash. It is not a valid input to the current full comparator, which must
continue to reject redacted fields and mismatched receiver identities.

These two observations are not enough to classify all extension permutations or
all bytes in extension 65037 as harmless, or to authorize a normalization rule.
In particular, extension order is fingerprint evidence, opaque bytes might
encode meaningful offer/configuration fields, and a syntactically malformed or
adversarial input must not become equivalent merely because its ID is known.
The existing raw evidence remains private and unchanged. The synthetic test file
in this directory uses fabricated bytes only; it characterizes today's strict
behavior and deliberately expects reordered and opaque-different inputs to
remain unequal. It does not change the comparator or claim Chrome parity.

Before considering a change to normalization:

1. Obtain independent official protocol/Chromium implementation evidence for
   the exact observed behavior and review field boundaries. Record sources,
   version and normalization rationale; never infer equivalence solely from a
   TLS extension number or one pair of captures.
2. Recheck current desktop Stable and capture repeated fresh, independent Chrome
   processes on the same host with the same exact executable, receiver source,
   certificate, trust, flags, locale, request scenario and redaction policy.
   Store hashes, full raw private receipts, host/runtime/collector identities,
   unsuccessful launches, and a bounded count of repeats. Use a new certificate
   if needed and recapture every side against it; the original certificate expires
   2026-11-29 20:33:59 UTC. No existing receipt is rewritten.
3. Compare raw and currently normalized structures side by side. Explicitly
   account for Chrome GREASE placements, any observed permutation constraints,
   session resumption/PSK rejection, ALPN and opaque-extension parsing. If the
   equivalence class cannot be justified or a wire field cannot be safely parsed,
   retain fail-closed behavior. Preserve exact data for diagnostic inspection.
4. Add synthetic positive controls for each individually justified variation and
   pair each with negatives: missing/duplicate/extra extension, altered semantic
   payload, cipher/group/key-share/ALPN and length, malformed/truncated vector,
   unsupported PSK/ticket, HTTP/2 SETTINGS order/value/flags, pseudo-header and
   value, receiver/binary/adapter/source/runtime/certificate/scenario mismatch,
   and redacted or missing values. Existing negative controls and budgets stay in
   force. Include a known different real client as a **negative**, not a consumer
   acceptance substitute.
5. A downstream transport owner must separately run an actual rebuilt consumer
   using the same reviewed endpoint/certificate/scenario and independently
   identified artifact. A Chrome-to-Chrome self-check, even repeated, does not
   establish consumer TLS/HTTP2, UA, or full network parity.

The separate navigator fixture uses an explicitly configured `en-US` locale,
Playwright 1.58.2 and routed HTTP; the wire capture uses a default locale,
Playwright 1.65.1 and real HTTPS. Their user-agent, low-entropy UA headers and
accept header agree, while `accept-language` differs. Treat this as an
uncontrolled environment delta, not a value to discard or silently normalize.

The four synthetic controls passed on 2026-11-29. No new Chrome
or network capture was made; no Surf source, app, service or fixture was accessed.
