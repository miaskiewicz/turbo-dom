# Local transport capture (experimental)

`loopback.mjs` is a one-connection loopback receiver. It records the raw first
ClientHello handshake bytes, decrypted HTTP/2 frame metadata including ordered
SETTINGS IDs and values, and a redacted server-decoded header list. It does not
record compressed HEADERS or body bytes, and does not assert Chrome or consumer
parity. The ClientHello can contain identifying SNI or session material; retain
receipts privately, do not send credentials, use a clean temporary profile and
a test endpoint only. ALPN must negotiate `h2`. Incomplete, oversized,
malformed or timed-out captures fail. `--out` reserves a new mode-0600 file
exclusively and never intentionally replaces an existing file.

Use a fresh test-only certificate with an IP/localhost subjectAltName and private
key, both outside the repo. An isolated Chrome profile may trust its CA or use an
explicit SPKI-limited exception for that certificate; record the precise launch
arguments and trust setup. The downstream adapter must use that same trusted
certificate and endpoint, rather than disabling verification globally. The capture
requires only Node's net/tls/http2 modules; certificate creation needs a local
certificate tool such as OpenSSL. It binds only 127.0.0.1; listener execution and
adapter launches are separate from the offline parser tests.

```sh
node tools/parity/network/loopback.mjs --cert CERT.pem --key KEY.pem --out NEW.json
# On its readiness JSON, a separately controlled adapter requests
# https://127.0.0.1:PORT/parity exactly once, then exits.
node --test tools/parity/network/test_loopback.mjs tools/parity/network/test_loopback_e2e.mjs
```

The adapter protocol uses a separate browser receipt and consumer receipt,
never one merged identity: capture source SHA256 and revision, exact command and
launch flags, binary SHA256, version/runtime, OS, certificate/SPKI identity, URL,
request scenario, timestamp, and receiver receipt hash. A Chrome adapter must
verify the approved Chrome executable hash/version and CDP runtime against
`scripts/agent/chrome-oracle-pin.json`; a consumer adapter must identify and run
its own actual rebuilt transport binary. `chrome-adapter.mjs` verifies the pinned
Chrome binary and CDP runtime and records the source revision, SPKI exception,
launch flags and receiver hash. It requires a clean committed checkout and two
new paths (use an ignored evidence directory or outside the checkout). It does
not establish an OS-level network boundary: isolate the browser and descendants
before running it. Capture against the current independently verified Stable pin.

`compare.py` requires the two receipts, raw wire files, actual binaries, consumer
adapter source and clean source checkout, and the certificate. It verifies hashes,
source revisions, pin, runtime, certificate, protocol, scenario and request
headers, then compares ordered observations. It normalizes only ClientHello
random, session ID contents (length retained), GREASE numeric identities in
known vectors, ephemeral key-share bytes (group and length retained), and the
ephemeral loopback port in the verified authority. Unknown extension payloads
stay byte-for-byte; PSK/binder and nonempty session tickets fail closed. Redacted
headers fail comparison, because their equality is unknown. The strict comparison
can reject real equivalent clients and must not be broadened without separately
reviewed evidence. TLS/HTTP2 capability and UA Client
Hints require separately documented scenarios. A passing capture or matching
headers alone is not a network-parity pass.

The local host's Node is v26.11.0 (OpenSSL 3.6.5) and OpenSSL CLI is available;
these observations do not pin them for future runs. No dependency was installed.
The parser and localhost Node HTTP/2 client tests passed 8/8, including trusted
TLS, rejection of an untrusted certificate and non-h2 ALPN, timeout, malformed
fragmented input, no overwrite and a dangling symlink. The retained local log
`.evidence/chrome158/network-loopback-selftest/e2e-header-update.log` has SHA256
`b60f95eae6bcea8ff5e5f274ab06fc86d5e34fd9303be7b198b54429a2ef6e94`.
Initial failure logs are retained separately. These are receiver tests, not a
Chrome or downstream transport capture or parity result.
