# Bounded integrated mode receipts

Source: `8f5769ae780ea55fceec1a08b9325b6982f773f6`. The checkout was clean before the native build and after each of 40 single-variant executions. This is a bounded host/mode proof, not the frozen 401 battery. No Chrome process was run; “Chrome mode” means the candidate option `chrome-158`.

Four native probes were built directly from that checkout with the pinned patched SDK, then copied to read-only files under `/private/tmp/dual-mode-integrated-8f5769ae7/probes`. The manifest saves their hashes, exact command/environment, SDK hashes, generated V8 input hashes, source/helper hashes and raw build log. Binary hashes and addon hashes stayed fixed throughout the run. These are local build records, not independent build attestation. Binaries are not committed. Existing npm parser/CSS addon bytes were recorded; those addons were not rebuilt from this commit.

| Sample | Chrome mode pass/fail | Spec mode pass/fail |
| --- | --- | --- |
| npm PI XHTML | 35 / 14 | 49 / 0 |
| browser-env PI XHTML | 35 / 14 | 49 / 0 |
| native parity route | 2 / 0 | 2 / 0 |
| native async route | 14 / 0 | 14 / 0 |
| native classic route | 186 / 0 | 186 / 0 |
| native frame route | 13 / 0 | 13 / 0 |

All 12 rows above completed with real mode receipts. The frame rows include checked root and real child policy; no child replacement was needed. Original WPT assertions were kept. The 14 PI failures in Chrome mode were not suppressed. Spec score JSON has no Chrome oracle input. Host models remain provisional where the harness already labels them so; these counts do not prove full DOM conformance.

The other 28 rows are the exact 14 reviewed Observable sources in both modes. All reached the real mode-aware factory, then stopped as **unsupported: Observable runtime provider unavailable**. At this source both `Observable` and `Subscriber` are absent. They did not execute Observable WPT assertions and do not establish Observable host readiness. No held overlay, fake provider or forced outcome was used. The small provider diagnostic also exposed the old guard’s rejection of genuine spec constructors; later commits `90034aff6` and `b690f03c0` repair that guard with private-brand, ordering, real timer and native Request checks. Fresh Observable receipts still require the genuine provider implementation. These original unsupported rows remain unchanged.

`raw-files.json.gz` is a JSON map from original filename to exact UTF-8 bytes as a string. It holds all report JSON, strict score JSON, journals, stderr, build log and provider diagnostic. The manifest binds every raw file and gives each sample’s exact invocation.

Verify packed bytes and optional historical source/binaries:

```sh
python3 verify.py --repo /path/to/turbo-dom \
  --probes /private/tmp/dual-mode-integrated-8f5769ae7/probes
```

To reproduce, use a clean checkout of the exact source commit above, the pinned WPT checkout, the reviewed SDK and a fresh output directory:

```sh
python3 reproduce.py --repo /path/to/clean/source \
  --out /private/tmp/new-dual-mode-proof \
  --wpt /private/tmp/wpt-e4262470 \
  --target /private/tmp/turbo-dom-wpt-target \
  --sdk /path/to/reviewed/turbo-test-0810-sdk \
  --source 8f5769ae780ea55fceec1a08b9325b6982f773f6
```
