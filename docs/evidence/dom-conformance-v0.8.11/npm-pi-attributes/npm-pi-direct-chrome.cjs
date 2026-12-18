const { chromium } = require('/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core');
(async () => { const browser = await chromium.launch({executablePath:'/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing',headless:true}); const page = await browser.newPage(); const observed = await page.evaluate(() => {
const doc = document.implementation.createDocument(null, 'root');
const pi = document.createProcessingInstruction('x', 'a="1" b="2"');
const log=[];
pi.setAttribute({toString(){log.push('name');pi.data='c="3"';doc.adoptNode(pi);return 'x';}},{toString(){log.push('value');pi.data='d="4"';return 'y';}});
const reentry=[log,pi.ownerDocument===doc,pi.data,pi.getAttributeNames(),pi.getAttribute('x')];
const range=document.createRange();range.setStart(pi,1);range.collapse(true);pi.setAttribute('x','yy');const rangeResult=[range.startContainer===pi,range.startOffset];
pi.setAttribute('$foo','v');const before=pi.getAttribute('$foo');pi.data=pi.data;const after=pi.getAttribute('$foo');
const clone=pi.cloneNode();const ordered=document.createProcessingInstruction('x','a=\"1\" x=\"2\"');ordered.setAttribute('c','3');const cloneOrder=[ordered.getAttributeNames(),ordered.cloneNode().getAttributeNames()];
const brands=['hasAttributes','getAttributeNames','getAttribute','hasAttribute','setAttribute','removeAttribute','toggleAttribute'].map(n=>{try{pi[n].call({},'x','y');return 'no throw'}catch(e){return e.name}});
return {reentry,rangeResult,cloneOrder,sameData:[before,after],clone:[pi.getAttributeNames(),clone.getAttributeNames()],brands}; }); console.log(JSON.stringify({version:browser.version(),observed}));await browser.close(); })().catch(e=>{console.error(e);process.exit(1)});
