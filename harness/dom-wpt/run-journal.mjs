// A journal preserves completed variants without claiming a partial battery is complete.
import {closeSync,fsyncSync,openSync,readFileSync,writeSync,realpathSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
export function createJournal(path,header) {
 const fd=openSync(path,'wx',0o600);let closed=false;
 const write=record=>{if(closed)throw Error('journal closed');const bytes=Buffer.from(JSON.stringify(record)+'\n');let offset=0;while(offset<bytes.length){const count=writeSync(fd,bytes,offset,bytes.length-offset);if(count<=0)throw Error('short journal write');offset+=count;}fsyncSync(fd);};
 try {write({kind:'header',version:1,...header});}catch(error){closeSync(fd);throw error;}
 return {record(index,report){write({kind:'variant',index,report});},finish(totals){write({kind:'complete',totals});closeSync(fd);closed=true;},close(){if(!closed){closeSync(fd);closed=true;}}};
}
export function readJournal(text) {
 const completeLine=text.endsWith('\n'),lines=text.split('\n');lines.pop();
 if(!lines.length)throw Error('missing complete journal header');
 const header=JSON.parse(lines.shift());if(header.kind!=='header'||header.version!==1||!Array.isArray(header.variants))throw Error('invalid journal header');
 const records=[];let footer=null;
 for(const line of lines){const row=JSON.parse(line);if(footer)throw Error('data after journal footer');if(row.kind==='variant'){const expected=header.variants[records.length];if(row.index!==records.length||!expected||row.report?.file!==expected.source||row.report?.variant!==expected.url)throw Error('invalid journal variant');records.push(row.report);}else if(row.kind==='complete'){if(records.length!==header.variants.length)throw Error('premature journal footer');footer=row;}else throw Error('invalid journal entry');}
 return {kind:'WPT journal inspection; not a battery report',state:footer&&completeLine?'recorded':'partial',header,records,footer,discardedIncompleteLine:!completeLine};
}
if(process.argv[1] && fileURLToPath(import.meta.url)===realpathSync(process.argv[1])) {
 if(!process.argv[2])throw Error('usage: run-journal.mjs JOURNAL');
 console.log(JSON.stringify(readJournal(readFileSync(process.argv[2],'utf8')),null,2));
}
