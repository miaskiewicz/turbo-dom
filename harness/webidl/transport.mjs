// A JSON body cannot prove that its producer completed or used the chosen mode.
export function verifyTransport(run, engine, mode) {
 if(run.error||run.status!==0||run.signal)throw Error(`${engine} process did not exit cleanly: ${run.error?.code??run.status??run.signal}`);
 if(engine!=='rust')return {exit:0,signal:null};
 const prefix='turbo-dom-wpt-conformance:';
 const records=String(run.stderr).split('\n').filter(line=>line.startsWith(prefix)).map(line=>JSON.parse(line.slice(prefix.length)));
 const expected=mode==='strict'?'spec':'chrome-158';
 if(!records.length||records.some(r=>r.engine!=='browserEnv'||r.mode!==expected||r.control!=='pi-replacement-character'||r.accepted!==(mode==='strict')))throw Error('Rust conformance mode attestation missing or mismatched');
 return {exit:0,signal:null,attestation:records};
}
export function transportReport(data, run, engine, mode) {
 try{return {...data,transport:{verified:true,...verifyTransport(run,engine,mode)}};}
 catch(error){return {...data,observedComplete:data.complete,complete:null,error:String(error.message),transport:{verified:false,exit:run.status,signal:run.signal??null}};}
}
