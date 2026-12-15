async function probe(document) {
 const out=[], F = () => document.createElement('form'), E=() => document.createElement('div'), B=() => document.createElement('button');const cases=[()=>new FormData(null),()=>new FormData({}),()=>new FormData(undefined,B()),()=>new FormData(F(),null),()=>new FormData(F(),E()),()=>new FormData(F(),B()),()=>new Blob([new Uint8Array([0,255]).subarray(1)]),()=>new File([], 'x', {lastModified:Infinity}),()=>new Blob([], {endings:'NATIVE'}),()=>new Blob(['abc']).slice(0,undefined,Symbol()),()=>new File([], 'x', {lastModified:1n})];
 for(const c of cases)try{const x=c();out.push(['ok',x instanceof Blob?[x.size,x.type,x.lastModified??null]:null])}catch(e){out.push([e.name])}return out;
}
