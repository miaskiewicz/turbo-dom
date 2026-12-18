(async()=>{
  const u32=n=>[n>>>24,(n>>>16)&255,(n>>>8)&255,n&255];
  const crc=bytes=>{let c=0xffffffff;for(const b of bytes){c^=b;for(let i=0;i<8;i++)c=(c>>>1)^((c&1)?0xedb88320:0);}return(c^0xffffffff)>>>0};
  const chunk=(type,data)=>{const a=[...Array.from(type,c=>c.charCodeAt(0)),...data];return [...u32(data.length),...a,...u32(crc(a))]};
  let nonce=40;
  const png=()=>{const raw=[0,++nonce,0,0,255,0,77,255,255];let a=1,b=0;for(const n of raw){a=(a+n)%65521;b=(b+a)%65521}const z=[120,1,1,raw.length,0,(~raw.length)&255,255,...raw,...u32((b<<16)|a)];const bytes=[137,80,78,71,13,10,26,10,...chunk('IHDR',[...u32(2),...u32(1),8,6,0,0,0]),...chunk('IDAT',z),...chunk('IEND',[])];return 'data:image/png,'+bytes.map(b=>'%'+b.toString(16).padStart(2,'0')).join('')};
  const pixels=image=>{const c=document.createElement('canvas');c.width=2;c.height=1;const ctx=c.getContext('2d');ctx.fillStyle=ctx.createPattern(image,'repeat');ctx.fillRect(0,0,2,1);if(typeof __canvasPngTest!=='undefined')return {snapshot:__canvasPngTest.snapshotJSON(ctx)};return Array.from(ctx.getImageData(0,0,2,1).data)};
  const state=(i,url)=>[i.complete,i.naturalWidth,i.naturalHeight,i.currentSrc===url,i.currentSrc===''];
  const result=[];
  for(const kind of ['connected','detached','adjacent','outer','fragment','shadow','template','inert','parser']){
    const url=png(),html='<section><img src="'+url+'"></section>';let root;
    if(kind==='connected'||kind==='detached'||kind==='adjacent'||kind==='outer'){
      root=document.createElement('div');if(kind!=='detached')document.body.append(root);
      if(kind==='adjacent')root.insertAdjacentHTML('beforeend',html);
      else if(kind==='outer'){root.innerHTML='<i></i>';root.firstChild.outerHTML=html;}
      else root.innerHTML=html;
    }
    if(kind==='fragment')root=document.createRange().createContextualFragment(html);
    if(kind==='shadow'){const host=document.createElement('div');document.body.append(host);root=host.attachShadow({mode:'open'});root.innerHTML=html;}
    if(kind==='template'){const t=document.createElement('template');t.innerHTML=html;root=t.content;}
    if(kind==='inert'){const d=document.implementation.createHTMLDocument('x');d.body.innerHTML=html;root=d.body;}
    if(kind==='parser')root=new DOMParser().parseFromString('<!doctype html><body>'+html,'text/html').body;
    const events=[];root.addEventListener('load',e=>events.push(['load',e.isTrusted]),true);root.addEventListener('error',e=>events.push(['error',e.isTrusted]),true);
    await Promise.resolve();
    const image=root.querySelector('img'),micro=state(image,url),decode=await image.decode().then(()=>'resolved',e=>e.name);
    result.push([kind,micro,decode,events,decode==='resolved'?pixels(image):null]);
  }
  for(const kind of ['template-append','inert-adopt','template-clone']){
    const url=png(),html='<img src="'+url+'">';let image;
    if(kind==='inert-adopt'){const d=document.implementation.createHTMLDocument('x');d.body.innerHTML=html;image=d.body.firstChild;}
    else{const t=document.createElement('template');t.innerHTML=html;image=(kind==='template-clone'?t.content.cloneNode(true):t.content).firstChild;}
    const events=[];image.onload=e=>events.push(e.isTrusted);
    const before=state(image,url);
    if(kind==='inert-adopt')document.adoptNode(image);else document.body.append(image);
    await Promise.resolve();const micro=state(image,url);await image.decode();
    result.push([kind,before,micro,events,pixels(image)]);
  }
  for(const kind of ['removed-pending','changed-pending']){
    const url=png(),holder=document.createElement('div');document.body.append(holder);holder.innerHTML='<img src="'+url+'">';
    const image=holder.firstChild,events=[];image.onload=e=>events.push(e.isTrusted);let selected=url;
    if(kind==='removed-pending')image.remove();else{selected=png();image.src=selected;}
    await Promise.resolve();const micro=state(image,selected);await image.decode();
    result.push([kind,micro,events,pixels(image)]);
  }
  return JSON.stringify(result);
})()
