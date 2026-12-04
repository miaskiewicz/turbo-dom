import { defineConfig } from 'vitest/config';
import { fileURLToPath } from 'node:url';

// Bigger, getComputedStyle-heavy vitest suite for the js-vs-rust css-backend
// comparison — a realistic "actual vitest build with turbo-dom in it", unlike the
// synthetic bench/css-backend.mjs microbench. Pick the backend with
//   TURBO_DOM_CSS_BACKEND=js|rust   (default js)
// and scale the workload with BENCH_BLOCKS / BENCH_CARDS / BENCH_REPEATS.
// G2: pick the Rust result transport with
//   TURBO_DOM_CSS_RESULT_PROTOCOL=wire-v1|wire-bin-v1   (default wire-v1)
// to A/B the JSON wire against the compact binary codec.
// Run (from a worktree that has node_modules + built css artifacts):
//   TURBO_DOM_CSS_BACKEND=rust npx vitest run -c bench/vitest-css/vitest.config.mjs
export default defineConfig({
  test: {
    include: [fileURLToPath(new URL('./heavy.test.jsx', import.meta.url))],
    environment: fileURLToPath(new URL('../../src/environment/vitest.mjs', import.meta.url)),
    setupFiles: [fileURLToPath(new URL('./setup.js', import.meta.url))],
    environmentOptions: {
      turboDom: {
        url: 'http://localhost/',
        cssBackend: process.env.TURBO_DOM_CSS_BACKEND || 'js',
        cssResultProtocol: process.env.TURBO_DOM_CSS_RESULT_PROTOCOL || 'wire-v1',
      },
    },
  },
});
