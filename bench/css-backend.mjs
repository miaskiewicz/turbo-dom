// getComputedStyle throughput: JS css backend vs Rust css backend.
//
//   npm run bench:css
//   node bench/css-backend.mjs            # both backends, cold + warm
//   node bench/css-backend.mjs js|rust    # one backend only
//
// Why this harness exists: npm currently ships the JS css cascade (`cssBackend:'js'`)
// and keeps the Rust css backend (`cssBackend:'rust'`, native/wasm artifact) off.
// The migration goal is to flip npm onto the Rust backend; this is the deterministic,
// reusable signal for whether the Rust path is fast enough to replace the JS one.
// Needs the css artifacts built first (`npm run build:css`); if the Rust backend
// can't load it says so and benches JS alone.
import { createEnvironment } from '../src/runtime/index.mjs';

const N = 200; // cards

function fixture() {
  const style = `<style>
    .card { color: #111; font-size: 14px; padding: 4px 6px; margin: 2px; border: 1px solid #ccc }
    .card .title { font-weight: bold; color: navy; font-size: 16px }
    .card.alt { background: #eee; color: #222 }
    main .card:nth-child(2n) { color: #333 }
    .card p { line-height: 1.4; color: #444 }
  </style>`;
  let h = '<!doctype html><html><head>' + style + '</head><body><main class="grid">';
  for (let i = 0; i < N; i++) {
    h += `<div class="card ${i % 2 ? 'alt' : ''}" id="c${i}">` +
         `<h2 class="title">T${i}</h2><p>body ${i}</p></div>`;
  }
  return h + '</main></body></html>';
}
const HTML = fixture();
const PROPS = ['color', 'font-size', 'font-weight', 'line-height', 'background-color'];

// Probe whether a backend actually resolves. Rust backend throws/returns null when
// its artifact is absent; we detect that once rather than per-iteration.
function backendAvailable(backend) {
  try {
    const { window, document } = createEnvironment(HTML, { cssBackend: backend });
    const el = document.querySelector('.card .title');
    const cs = window.getComputedStyle(el);
    // Touch a value so a lazy backend actually engages.
    void cs.getPropertyValue('color');
    return true;
  } catch {
    return false;
  }
}

let SINK = 0;
// Time-boxed best-of-N: each run executes `body` until a wall-clock deadline and
// counts ops, so total runtime is bounded (~warm + runs*ms) regardless of backend.
function timed(body, { ms = 300, runs = 5, warmMs = 120 } = {}) {
  const box = (budget) => {
    let ops = 0;
    const start = process.hrtime.bigint();
    const dl = start + BigInt(budget) * 1_000_000n;
    do { ops += body(); } while (process.hrtime.bigint() < dl);
    return ops / (Number(process.hrtime.bigint() - start) / 1e9);
  };
  box(warmMs); // warm JIT, result discarded
  let best = 0;
  for (let r = 0; r < runs; r++) best = Math.max(best, box(ms));
  return best; // ops/s
}

// COLD: fresh env each op, read one card's full computed style (first-call cascade).
function coldOps(backend) {
  return timed(() => {
    const { window, document } = createEnvironment(HTML, { cssBackend: backend });
    const el = document.querySelector('#c150 .title');
    const cs = window.getComputedStyle(el);
    for (const p of PROPS) SINK += cs.getPropertyValue(p).length;
    return 1;
  });
}

// WARM: one env, read every card title's computed style repeatedly (cache behaviour).
// Returns per-element gCS ops/s.
function warmOps(backend) {
  const { window, document } = createEnvironment(HTML, { cssBackend: backend });
  const titles = document.querySelectorAll('.card .title');
  return timed(() => {
    for (let i = 0; i < titles.length; i++) {
      const cs = window.getComputedStyle(titles[i]);
      for (const p of PROPS) SINK += cs.getPropertyValue(p).length;
    }
    return titles.length;
  });
}

const fmt = (n) => Math.round(n).toLocaleString().padStart(14);
const which = (process.argv[2] || 'both').toLowerCase();
const backends = which === 'both' ? ['js', 'rust'] : [which];

console.log(`css backend bench — ${N} cards, ${PROPS.length} props/read, best-of-6 (ops/s, higher=faster)\n`);
console.log('  backend   cold (env+gCS/s)   warm (gCS/elem/s)');
const results = {};
for (const b of backends) {
  if (!backendAvailable(b)) {
    console.log(`  ${b.padEnd(8)} unavailable (artifact not built? run: npm run build:css)`);
    continue;
  }
  const cold = coldOps(b);
  const warm = warmOps(b);
  results[b] = { cold, warm };
  console.log(`  ${b.padEnd(8)} ${fmt(cold)}   ${fmt(warm)}`);
}
if (results.js && results.rust) {
  console.log(`\n  rust/js ratio   cold ${(results.rust.cold / results.js.cold).toFixed(2)}x   warm ${(results.rust.warm / results.js.warm).toFixed(2)}x  (>1 = rust faster)`);
}
console.log(`\nsink=${SINK} (ignore — dead-code-elimination guard)`);
