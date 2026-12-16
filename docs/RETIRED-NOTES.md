# Retired planning and release notes

Use the [current architecture](CONSOLIDATION.md), [usage guide](../README.md),
[performance runbook](CASCADE-PERFORMANCE.md) and [release notes](RELEASE-v0.8.11.md)
for current instructions.

The [historical archive](../evidence/retired-markdown/planning-and-release-history.json.gz)
preserves the exact UTF-8 bytes, original paths, byte counts and SHA-256 hashes of
six retired notes. The original source commit is recorded in the archive.
These notes describe the original npm design, finished v0.8.9 experiments, the
v0.7.0 mutation audit and historical ImageData consumer checks. They are historical
data, not current plans, contracts or release validation. Raw results, fixtures,
images and machine-readable receipts remain at their original paths.

Archive entries:

- `turbo-dom-spec.md`
- `docs/benchmarks/experiments-0.8.9.md`
- `docs/benchmarks/css-architecture-experiments-2026-11-28.md`
- `tools/performance/css-direct-result-089.md`
- `tools/release/mutation-audit-0.7.0.md`
- `docs/IMAGEDATA-523-INTEGRATION.md`

To recover one entry without changing its bytes:

```python
import gzip
import hashlib
import json
from pathlib import Path

archive = Path("evidence/retired-markdown/planning-and-release-history.json.gz")
packet = json.loads(gzip.decompress(archive.read_bytes()))
entry = packet["files"]["turbo-dom-spec.md"]
content = entry["text"].encode("utf-8")
assert len(content) == entry["bytes"]
assert hashlib.sha256(content).hexdigest() == entry["sha256"]
Path("/tmp/turbo-dom-spec.md").write_bytes(content)
```
