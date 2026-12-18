import {createHash} from 'node:crypto';
import {existsSync,readFileSync,readdirSync} from 'node:fs';
import {join} from 'node:path';
export function addonHashes(repo) {
 const paths=['','native-css','native-promise','native-collections'];return paths.flatMap(dir=>{const folder=join(repo,dir);return existsSync(folder)?readdirSync(folder).filter(name=>name.endsWith('.node')).sort().map(name=>{const path=dir?`${dir}/${name}`:name;return {name:path,sha256:createHash('sha256').update(readFileSync(join(repo,path))).digest('hex')};}):[];});
}
export function validateBuildClaim(claim,implementation,trackedDiffSha256) {
 if(!claim || claim.sourceCommit!==implementation || claim.trackedDiffSha256!==trackedDiffSha256 || !claim.commands || typeof claim.commands!=='object' || Array.isArray(claim.commands) || !['parser','css','native'].every(key=>typeof claim.commands[key]==='string' && claim.commands[key].trim()))throw Error('build provenance must name this source and explicit parser, css and native commands');
 const payloads=['promise','collection'].filter(key=>Object.hasOwn(claim.commands,key));
 if(payloads.some(key=>typeof claim.commands[key]!=='string'||!claim.commands[key].trim()))throw Error('payload build claims require nonempty commands');
 return {kind:'caller-supplied build claim; binary-to-source identity unverified',sourceCommit:claim.sourceCommit,trackedDiffSha256:claim.trackedDiffSha256,commands:{parser:claim.commands.parser,css:claim.commands.css,native:claim.commands.native,...Object.fromEntries(payloads.map(key=>[key,claim.commands[key]]))}};
}
