# npm Node.textContent host

This exact frozen WPT fixture gets a pre-parsed document and suppressed testharness output. The fixture checks detached nodes and Document/DocumentType textContent; it does not inspect the reporter UI. Suppression avoids a reporter failure and is recorded as a provisional classic host. The fixture, harness and reporter byte hashes and exact closure are checked before execution.

The local npm run and Chrome for Testing 158.0.8127.88 report the same 81 subtest IDs. Chrome passes all; npm passes 71 and fails 10 Document/DocumentType textContent checks. No failures are hidden; both local pass and fail results stay provisional. The npm report records tracked host edits and uses a parser addon symlinked to the separately built release artifact; it is not a final-source battery result. The Chrome row is extracted from the frozen 7c1e278a9 run and retains its binary hash and resource evidence.

Saved result SHA-256:

- `chrome-row.json`: `5c7c6f229b82f83243e025a75a76415d679724c91f4f43cab44b7b1aead4d2ea`
- `npm.json`: `cf0dca7d67c6518dd5b8be5db625442cb5a821f03a557acd31a6b98aa8b4ab79`
