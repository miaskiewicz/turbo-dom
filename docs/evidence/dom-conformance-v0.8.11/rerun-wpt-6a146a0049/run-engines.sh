#!/bin/bash
set -o pipefail
cd /Users/grzegorz/github-flux/turbo-dom
OUT=/private/tmp/dom-full-6a146a0049
COMMON=(--execute --wpt /private/tmp/wpt-e4262470 --common-selection "$OUT/preflight.json" --frozen-selection "$OUT/frozen-selection.json" --build-provenance "$OUT/build-claim.json")
for engine in npm browserEnv chrome; do
  case "$engine" in
    npm) EXTRA=() ;;
    browserEnv) EXTRA=(--probe "$OUT/artifacts/parity_probe" --document-probe "$OUT/artifacts/wpt_document_probe" --async-probe "$OUT/artifacts/wpt_async_probe" --classic-probe "$OUT/artifacts/wpt_classic_probe") ;;
    chrome) EXTRA=(--chrome '/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing' --playwright /Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core) ;;
  esac
  if [ -e "$OUT/$engine-report.json" ] || [ -e "$OUT/$engine-journal.jsonl" ]; then echo "existing engine output: $engine"; exit 1; fi
  echo "START $engine $(date -u +%FT%TZ)"
  node harness/dom-wpt/battery-run.mjs "${COMMON[@]}" --engine "$engine" --journal "$OUT/$engine-journal.jsonl" "${EXTRA[@]}" > "$OUT/$engine-report.json" 2> "$OUT/logs/$engine-stderr.log"
  code=$?
  echo "END $engine status=$code $(date -u +%FT%TZ)"
  echo "$code" > "$OUT/$engine-exit-status.txt"
  if [ "$code" != 0 ] && [ "$code" != 2 ]; then exit "$code"; fi
  node -e 'let d=JSON.parse(require("fs").readFileSync(process.argv[1])); if(d.reports.length!==401)throw Error("incomplete report"); console.log(JSON.stringify({engine:d.engine,totals:d.totals}));' "$OUT/$engine-report.json" || exit 1
done
