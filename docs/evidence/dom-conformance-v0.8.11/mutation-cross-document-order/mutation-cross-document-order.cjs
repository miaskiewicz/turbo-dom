const { chromium } = require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async () => {
  const browser = await chromium.launch({ executablePath: process.argv[2], headless: true });
  try {
    const page = await browser.newPage();
    const result = await page.evaluate(async () => {
      const a = document.implementation.createHTMLDocument('a');
      const b = document.implementation.createHTMLDocument('b');
      const f = document.createElement('iframe'); document.body.append(f);
      const c = f.contentDocument; f.remove();
      const docs = [a, b, c];
      const labels = new Map(docs.map((d, i) => [d.body, String(i)]));
      const order = [];
      const observer = new MutationObserver(records => {
        order.push(records.map(r => labels.get(r.target) + ':' + r.attributeName).join(','));
        if (order.length === 1) b.body.setAttribute('from-callback', '1');
      });
      for (const d of docs) observer.observe(d.body, { attributes: true });
      c.body.setAttribute('x', '1'); a.body.setAttribute('y', '1');
      b.body.setAttribute('z', '1'); c.body.setAttribute('last', '1');
      await Promise.resolve(); await Promise.resolve();
      observer.disconnect();
      return order;
    });
    console.log(JSON.stringify({version: browser.version(), result}));
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
