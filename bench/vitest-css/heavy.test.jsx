// getComputedStyle-heavy React/RTL suite — the realistic css-backend comparison
// workload. Each block renders a styled card grid and reads computed style on the
// same elements REPEATEDLY at an unchanged DOM version (the warm-cache pattern a
// real app hits via layout effects, measurement loops and repeated toHaveStyle
// assertions). Scale via env: BENCH_BLOCKS (test count), BENCH_CARDS (elements per
// render), BENCH_REPEATS (warm re-reads per element).
import { test, expect } from 'vitest';
import { render, cleanup } from '@testing-library/react';

// Defaults sized so the SLOWEST config (rust, warm cache OFF, ~250 gCS/s) finishes
// in ~30-40s; the warm-cache config collapses that to ~1s. Scale up via env.
const BLOCKS = Number(process.env.BENCH_BLOCKS || 20);
const CARDS = Number(process.env.BENCH_CARDS || 40);
const REPEATS = Number(process.env.BENCH_REPEATS || 4);
const PROPS = ['color', 'font-size', 'font-weight', 'line-height', 'background-color'];

function Grid() {
  return (
    <div className="grid">
      <style>{`
        .card { color: #112233; font-size: 14px; padding: 4px 6px; margin: 2px; border: 1px solid #ccc; background: #fff }
        .card.alt { background: #eeeeee; color: #223344 }
        .grid .card .title { font-weight: bold; color: navy; font-size: 16px }
        .grid .card:nth-child(2n) { color: #333333 }
        .card p { line-height: 1.4; color: #444444 }
      `}</style>
      {Array.from({ length: CARDS }, (_, i) => (
        <div key={i} className={`card ${i % 2 ? 'alt' : ''}`} data-testid={`c${i}`}>
          <h2 className="title">T{i}</h2>
          <p>body {i}</p>
        </div>
      ))}
    </div>
  );
}

let sink = 0;

for (let b = 0; b < BLOCKS; b++) {
  test(`gCS-heavy block ${b}: ${CARDS} cards x ${REPEATS} warm reads`, () => {
    const { container, unmount } = render(<Grid />);
    // .card, .card .title and .card p -> ~3 matched elements per card, a mix of
    // tag/class/descendant/:nth-child rules so the cascade does real work.
    const els = container.querySelectorAll('.card, .card .title, .card p');
    expect(els.length).toBeGreaterThan(0);
    const t0 = performance.now();
    for (let r = 0; r < REPEATS; r++) {
      for (const el of els) {
        const cs = window.getComputedStyle(el);
        for (const p of PROPS) sink += cs.getPropertyValue(p).length;
      }
    }
    const ms = performance.now() - t0;
    if (process.env.BENCH_LOG) {
      // eslint-disable-next-line no-console
      console.log(`block ${b}: ${els.length * REPEATS} gCS in ${ms.toFixed(0)}ms`);
    }
    // backend-agnostic sanity: computed color resolves to rgb() on both backends
    // (keyword vs canonical differences — e.g. font-weight bold vs 700 — are a real
    // backend difference, not a correctness check for a perf harness).
    expect(window.getComputedStyle(container.querySelector('.card .title')).getPropertyValue('color')).toMatch(/^rgb/);
    unmount();
    // RTL's unmount() only unmounts React; it leaves the container div it appended to
    // document.body. Without this the body accumulates one empty container per block,
    // so the "same Grid 20x" workload this file documents is NOT actually re-rendered
    // into an identical document (each block's DOM grows). cleanup() removes the
    // mounted containers (what globals:true auto-cleanup does in the real suite), which
    // mirrors a real app's unmount and makes every block a genuinely identical render.
    cleanup();
  });
}

test('sink guard (dead-code-elimination)', () => {
  expect(sink).toBeGreaterThan(0);
});
