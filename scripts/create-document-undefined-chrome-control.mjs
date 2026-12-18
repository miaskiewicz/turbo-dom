import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
const args=process.argv.slice(2), get=name=>args[args.indexOf(name)+1];
if(!args.includes("--chrome") || !args.includes("--out") || !process.env.PLAYWRIGHT_CORE) throw Error("Pass --chrome, --out and PLAYWRIGHT_CORE");
const require=createRequire(import.meta.url), {chromium}=require(process.env.PLAYWRIGHT_CORE);
const chrome=get("--chrome"), source="crates/turbo-dom-browser-env/src/create_document_undefined_probe.js";
const sha=bytes=>createHash("sha256").update(bytes).digest("hex");
const browser=await chromium.launch({executablePath:chrome,headless:true,args:["--use-mock-keychain","--password-store=basic"]});
try {const page=await browser.newPage();const cases=JSON.parse(await page.evaluate(readFileSync(source,"utf8")));const data={chromeVersion:await browser.version(),chromeExecutableSha256:sha(readFileSync(chrome)),probe:source,probeSha256:sha(readFileSync(source)),cases};writeFileSync(get("--out"),JSON.stringify(data,null,2)+"\n",{flag:"wx"});} finally {await browser.close()}
