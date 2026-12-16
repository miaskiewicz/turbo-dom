import {createHash} from 'node:crypto';
import {NEXT50_CORE_MAIN_SOURCES} from './cohorts/next50-core.mjs';
const inertNames=new Set([
 'dom/nodes/moveBefore/moveBefore-disconnected-id-map.html',
 'dom/nodes/moveBefore/moveBefore-shadow-host-id-map.html',
]);
// Reviewed images are lookup targets with no URL; execution keeps original bytes.
export function preflightNext50Core(row,authored,checkedSource){
 if(row.url!=='/'+row.source||!inertNames.has(row.source)||createHash('sha256').update(authored).digest('hex')!==NEXT50_CORE_MAIN_SOURCES[row.source]?.sha256)return checkedSource;
 return checkedSource.replace(/<img\b[^>]*>/gi,'').replace(/document\.createElement\("img"\)/g,'document.createElement("span")');
}
