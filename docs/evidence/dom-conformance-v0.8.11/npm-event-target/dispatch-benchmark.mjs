import {pathToFileURL} from 'node:url';
const {createEnvironment}=await import(pathToFileURL(process.argv[2]+'/src/runtime/index.mjs'));
const env=createEnvironment('<!doctype html><body><span></span></body>');
const target=env.document.querySelector('span'),event=new env.window.Event('bench');let count=0;
if(process.argv[3]==='listener')target.addEventListener('bench',e=>{if(e.target===target)count++});
for(let i=0;i<10000;i++)target.dispatchEvent(event);
const samples=[];for(let j=0;j<5;j++){const start=performance.now();for(let i=0;i<200000;i++)target.dispatchEvent(event);samples.push(performance.now()-start)}
console.log(JSON.stringify({mode:process.argv[3],samples,count}));env.reset();
