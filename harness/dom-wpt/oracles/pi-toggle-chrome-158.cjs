const { chromium } = require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async () => {
  const browser = await chromium.launch({executablePath:'/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing',headless:true});
  try {
    const page = await browser.newPage();
    const result = await page.evaluate(() => {
      const p = document.createProcessingInstruction('x', '');
      const add = p.toggleAttribute('a');
      const keep = p.toggleAttribute('a', true);
      const remove = p.toggleAttribute('a', false);
      const invalid = document.createProcessingInstruction('x', '');
      invalid.setAttribute('a','\0');
      const cache = invalid.getAttribute('a') === '\0';
      const clone = invalid.cloneNode().hasAttributes();
      invalid.data = invalid.data;
      return {toggle:[typeof add,typeof keep,typeof remove],cache,clone,reparsed:invalid.hasAttributes()};
    });
    console.log(JSON.stringify({version:browser.version(),result}));
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
