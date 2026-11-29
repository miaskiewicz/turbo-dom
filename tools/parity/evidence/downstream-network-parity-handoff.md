# Downstream network parity handoff

Network transport and UA-profile implementation/acceptance belong to the
transport consumer owner (including turbo-surf where applicable). Turbo-dom
owns the reusable loopback receiver, Chrome adapter, strict comparator and
recorded Chrome evidence. A producer or Chrome-only pass is not consumer
acceptance; this worktree has not accessed turbo-surf apps, services or fixtures.
The existing evidence is a development oracle, not a release claim.

## Existing actual Chrome control

The independently verified mac-arm64 desktop Stable choice was Chrome for
Testing 158.0.8127.88, r1727472, with executable SHA256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`;
CDP reported V8 15.8.62.31. The 2026-11-28 23:16:54 UTC HTTPS GET used the
local h2 receiver and the test certificate documented in
[`chrome158-network-local.md`](chrome158-network-local.md).

Paths relative to the V8 worktree:

- `.evidence/chrome158/network-loopback-selftest/chrome-attempt5-receipt.json`:
  SHA256 `802f41f73749a5c515d637f6ef9708acbd34f1562ec0f067e0a42d7d578987fb`.
- `.evidence/chrome158/network-loopback-selftest/chrome-attempt5-wire.json`:
  SHA256 `8278e9c848125cd28456468e9ddbf2d56425f694c7c33d699a3e2658a636340e`.
- Earlier `chrome-attempt4-*` capture and `chrome-attempt{1,2,3}*` failure
  receipts/logs are preserved in the same directory. Attempt 4 contains two
  deliberately redacted headers and has a different receiver source hash.

The raw ClientHello can contain host/session identifiers; keep receipts private.
The old test certificate expires **2026-11-29 20:33:59 UTC**. Its private key is
local test material, not part of the repository. If the matching comparison
cannot be completed before expiry, create a new test-only certificate and
recapture both Chrome and consumer against that exact new certificate. Never
relabel the old receipt or disable certificate verification globally.

## Required calibration before acceptance

The strict comparator in `tools/parity/network/compare.py` currently rejects
legitimate Chrome-to-Chrome variation: the preserved .88 attempts 4 and 5 have
the same normalized cipher list and extension-ID multiset but different
extension order and extension 65037 opaque payload. Their HTTP/2 frame metadata
matched. The captures used different receiver versions, and attempt 4 has
redactions, so they cannot be fed as a valid matched pair. The strict rejection
is a known limitation, not evidence that their profiles differ semantically.
Do not sort or discard TLS fields based solely on those two observations.

The detailed source-only calibration proposal and fabricated-byte controls are
[`../network/CALIBRATION.md`](../network/CALIBRATION.md) and
`tools/parity/network/test_calibration_synthetic.py`; the synthetic controls
characterize today's rejection; all four passed on 2026-11-29. Before any
normalization change, independently review Chromium/protocol field semantics,
record repeated fresh Chrome captures under identical source/cert/flags/locale
and scenario, preserve wire data and failures, and add both positive controls
and paired negative controls. Retain checks for changed/missing/duplicate
extensions and semantic payloads, cipher/group/keyshare/ALPN/length, unsupported
PSK/tickets, malformed bytes, h2 SETTINGS order/value, headers and pseudo-header
order, missing/redacted values, certificate, source, binary, runtime and scenario.
Do not lower budgets or weaken the existing fail-closed checks.

A separately captured Chrome navigator fixture has an explicit `en-US` locale
and routed HTTP, while the wire control used the default locale and actual
HTTPS. Their UA/low-entropy UA headers and `accept` agree, but `accept-language`
differs (`en-US` versus `en-US,en;q=0.9`). Match the locale/scenario before
interpreting that field; do not silently discard it.

## Repeatable local workflow

From the turbo-dom worktree, with a reviewed Node, OpenSSL and Playwright Core:

1. Independently verify the current **desktop Stable** announcement and
   [Chrome for Testing Stable metadata](https://googlechromelabs.github.io/chrome-for-testing/).
   Resolve the platform binary and V8 revision through immutable Chromium DEPS,
   verify/hash the actual executable and update the reviewed pin only if needed.
2. Create a **new**, private evidence directory and a fresh test certificate:

   ```sh
   evidence="$PWD/.evidence/chrome158/network-paired-NEW"
   mkdir "$evidence"
   openssl req -x509 -newkey rsa:2048 -nodes -keyout "$evidence/key.pem" \
     -out "$evidence/cert.pem" -days 7 -subj /CN=localhost \
     -addext 'subjectAltName=DNS:localhost,IP:127.0.0.1'
   ```

   The directory must be new; keep the key private and out of Git.
3. In a clean committed turbo-dom checkout, record Chrome under a reviewed
   process-local network boundary. The prior profile is documented in
   `chrome158-network-local.md`; it permits loopback and Unix-domain sockets,
   but Chromium-descendant egress denial and indirect Unix-service access were
   **not independently proven**. Browser flags/request interception alone do
   not establish isolation. Supply actual paths and new output filenames:

   ```sh
   PLAYWRIGHT_CORE=/reviewed/path/to/playwright-core \
   node tools/parity/network/chrome-adapter.mjs \
     --chrome /verified/path/to/Chrome --cert "$evidence/cert.pem" \
     --key "$evidence/key.pem" --out "$evidence/chrome-receipt.json" \
     --wire "$evidence/chrome-wire.json"
   ```

   Run this command inside the reviewed sandbox, not directly on an unrestricted
   host. The adapter verifies binary hash/CDP version and records launch flags,
   source, certificate and receiver identities. Preserve failed outputs; never
   overwrite the existing Chrome control.
4. The downstream owner runs its **actual rebuilt consumer transport**, not a
   substitute client, against a fresh receiver invocation using the identical
   certificate, protocol, endpoint scenario, locale and relevant browser
   profile. Its adapter must record its actual binary hash, clean source
   revision, adapter hash, trust mode, runtime, receiver/wire hashes, endpoint,
   scenario and timestamp in the schema described by
   [`../network/README.md`](../network/README.md). Prove certificate validation
   and h2 ALPN; keep its receipt separate from Chrome's. Use only an isolated
   local endpoint; network ownership and consumer fixtures stay with that owner.
5. After calibration is reviewed, the comparator invocation is:

   ```sh
   python3 tools/parity/network/compare.py \
     --chrome-receipt "$evidence/chrome-receipt.json" \
     --chrome-wire "$evidence/chrome-wire.json" \
     --chrome-binary /verified/path/to/Chrome \
     --consumer-receipt "$evidence/consumer-receipt.json" \
     --consumer-wire "$evidence/consumer-wire.json" \
     --consumer-binary /path/to/actual/rebuilt/consumer \
     --consumer-adapter /path/to/reviewed/consumer-adapter \
     --consumer-source /path/to/clean/consumer/source \
     --cert "$evidence/cert.pem"
   ```

   The current comparator remains strict and may reject real Chrome
   nondeterminism; a mismatch is evidence to inspect, not permission to change
   expectations. Even a match establishes only its named GET/TLS/h2/header
   scenario. Run additional reviewed scenarios for UA Client Hints, uploads,
   connection reuse, redirects and other consumer behavior before broader claims.

No new browser/network recording, compilation or consumer comparison was run for
this handoff. User-agent or Chrome self-consistency is not downstream acceptance.
