import {readFileSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
const [repo,out,wpt]=process.argv.slice(2),{instrumentChromeResource}=await import(pathToFileURL(resolve(repo,'harness/dom-wpt/chrome-delivery.mjs')));
const sha=bytes=>createHash('sha256').update(bytes).digest('hex'),data=JSON.parse(readFileSync(resolve(out,'chrome-report.json'))),rows=[];
for(const report of data.reports.filter(row=>row.reason==='missing or invalid Chrome delivery evidence')) {
 const mismatches=[];
 for(const response of report.chromeDelivery?.responses??[]) {
  if(!response.resource)continue;
  let original=readFileSync(resolve(wpt,response.resource));if(response.kind==='instrumented-upstream')original=instrumentChromeResource('/'+response.resource,original);
  if(sha(original)===response.sha256)continue;
  const codecs=['windows-1252','utf-8','utf-16le','utf-16be'].filter(encoding=>sha(Buffer.from(new TextDecoder(encoding).decode(original)))===response.sha256);
  mismatches.push({resource:response.resource,kind:response.kind,expectedBytes:original.length,observedBytes:response.bytes,expectedSha256:sha(original),observedSha256:response.sha256,matchingDecodedTextCodecs:codecs});
 }
 rows.push({variant:report.variant,outcome:report.outcome,reason:report.reason,mismatches});
}
const summary={kind:'Diagnostic only; saved Chrome receipts remain rejected and unchanged',note:'A matching decoded-text hash explains Playwright/CDP body transcoding; it does not reconstruct or certify original received wire bytes or rescue any saved result.',rejectedVariants:rows.length,allMismatchesMatchWindows1252:rows.filter(row=>row.mismatches.length&&row.mismatches.every(x=>x.matchingDecodedTextCodecs.includes('windows-1252'))).length,rows};
writeFileSync(resolve(out,'chrome-delivery-diagnostics.json'),JSON.stringify(summary,null,2)+'\n');console.log(JSON.stringify({rejected:summary.rejectedVariants,allMismatchesMatchWindows1252:summary.allMismatchesMatchWindows1252}));
