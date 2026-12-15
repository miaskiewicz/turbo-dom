#!/bin/bash
set -euo pipefail
cd /Users/grzegorz/github-flux/turbo-dom
OUT=/private/tmp/dom-full-6a146a0049
node -e 'const fs=require("fs");const r=JSON.parse(fs.readFileSync(process.argv[1]));const lines=fs.readFileSync(process.argv[2],"utf8").trimEnd().split("\n");if(r.reports.length!==401||JSON.parse(lines.at(-1)).kind!=="complete"||r.totals.harnessError!==401)throw Error("blocked runner has not finished cleanly");' "$OUT/chrome-report.json" "$OUT/chrome-journal.jsonl"
mkdir "$OUT/blocked-chrome-environment"
mv "$OUT/chrome-report.json" "$OUT/chrome-journal.jsonl" "$OUT/chrome-exit-status.txt" "$OUT/logs/chrome-stderr.log" "$OUT/blocked-chrome-environment/"
printf '%s\n' 'Original sandboxed Chrome battery could not bind local HTTP servers (EPERM on 127.0.0.1). All 401 rows are harness errors before browser execution. Retained unchanged; excluded from Chrome comparison results. Follow-up real run uses escalated sandbox permissions, identical source, selection and binaries.' > "$OUT/blocked-chrome-environment/NOTE.txt"
echo "START real chrome $(date -u +%FT%TZ)"
set +e
node harness/dom-wpt/battery-run.mjs --execute --wpt /private/tmp/wpt-e4262470 --common-selection "$OUT/preflight.json" --frozen-selection "$OUT/frozen-selection.json" --build-provenance "$OUT/build-claim.json" --engine chrome --journal "$OUT/chrome-journal.jsonl" --chrome '/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing' --playwright /Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core > "$OUT/chrome-report.json" 2> "$OUT/logs/chrome-stderr.log"
code=$?
echo "$code" > "$OUT/chrome-exit-status.txt"
echo "END real chrome status=$code $(date -u +%FT%TZ)"
exit "$code"
