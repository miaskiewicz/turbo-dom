(async () => {
  const cases = [["rgb", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8DA4PsfAAeaAkwMuAuvAAAAAElFTkSuQmCC"], ["rgba", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAGklEQVR4nGNgZv/9/38UCwMDw3+G/+wcnP8BO+wGd/Wnxp4AAAAASUVORK5CYII="], ["percent", "data:image/png,%89%50%4E%47%0D%0A%1A%0A%00%00%00%0D%49%48%44%52%00%00%00%01%00%00%00%01%08%06%00%00%00%1F%15%C4%89%00%00%00%0D%49%44%41%54%78%9C%63%10%16%93%FC%0F%00%01%C4%01%42%A6%C3%7D%CA%00%00%00%00%49%45%4E%44%AE%42%60%82"], ["fragment", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGPgUbL4DwACCgFmeGgpMwAAAABJRU5ErkJggg==#ignored"], ["srgb", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAAXNSR0IArs4c6QAAAA1JREFUeJxj4BZT/A8AAbQBQpjY3jQAAAAASUVORK5CYII="], ["wide", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAIAAAAAABCAIAAAD5Kbc3AAAANElEQVR4nO3CMQ0AAAgDMAzsIPj3ioi9bTrZU1VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVyw/rHiBbBCHn8gAAAABJRU5ErkJggg=="], ["tall", "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAACAACAYAAAAb9C6wAAAAWklEQVR4nO3EMQ0AAAgDsP0IQAH+JYIOkvZoqmcjSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSZIkSdLvDgx/wlnFBWCWAAAAAElFTkSuQmCC"]];
  const result = [];
  const read = image => {
    const c=document.createElement('canvas');c.width='naturalWidth' in image?image.naturalWidth:image.width;c.height='naturalHeight' in image?image.naturalHeight:image.height;
    const ctx=c.getContext('2d');ctx.fillStyle=ctx.createPattern(image,'repeat');ctx.fillRect(0,0,c.width,c.height);
    const bytes=typeof __canvasPngTest!=='undefined'?JSON.parse(__canvasPngTest.snapshotJSON(ctx))[0][2].__canvasPattern.rgba:Array.from(ctx.getImageData(0,0,c.width,c.height).data);
    if(bytes.length<=64)return bytes;
    let hash=2166136261;for(const byte of bytes)hash=Math.imul(hash^byte,16777619)>>>0;
    return {width:c.width,height:c.height,fnv:hash};
  };
  for(const [name,url] of cases){
    const image=new Image(),order=[];
    image.onload=e=>order.push(['load',e.isTrusted]);
    image.src=url;order.push(['sync',image.complete,image.naturalWidth,image.currentSrc==='']);
    const done=image.decode().then(()=>order.push(['decode',image.complete,image.naturalWidth,image.currentSrc===url]));
    await Promise.resolve();order.push(['micro',image.complete,image.naturalWidth,image.currentSrc===url]);
    await done;
    const bitmap=await createImageBitmap(image);const bitmapPixels=read(bitmap);bitmap.close();
    result.push([name,order,image.naturalHeight,read(image),bitmapPixels]);
  }
  const image=new Image(),events=[];
  image.addEventListener('load',e=>events.push(['load',e.isTrusted]));
  image.src=cases[0][1];const first=image.decode().then(()=>'resolved',e=>e.name);
  image.src=cases[1][1];await image.decode();
  result.push(['replace',await first,events,image.naturalWidth,image.naturalHeight,read(image)]);
  events.length=0;image.src=cases[1][1];
  const same=[image.complete,image.naturalWidth,image.currentSrc===cases[1][1]];
  await image.decode();result.push(['same',same,events]);
  const repeat=new Image();repeat.src=cases[0][1];const repeatFirst=repeat.decode().then(()=>'resolved',e=>e.name);
  repeat.src=cases[0][1];await repeat.decode();result.push(['repeat-pending',await repeatFirst,read(repeat)]);
  const reentrant=new Image(),loads=[];let second;
  reentrant.onload=()=>{loads.push(reentrant.currentSrc===cases[0][1]?'first':'second');if(loads.length===1){reentrant.src=cases[1][1];second=reentrant.decode();}};
  reentrant.src=cases[0][1];const canceled=await reentrant.decode().then(()=>'resolved',e=>e.name);
  await second;result.push(['reentrant',canceled,loads,read(reentrant)]);
  const bad=new Image(),errors=[];bad.onerror=e=>errors.push(['error',e.isTrusted]);bad.src='data:image/png;base64,eA==';
  const failure=await bad.decode().then(()=>'resolved',e=>e.name);
  await new Promise(resolve=>setTimeout(resolve,10));
  result.push(['broken',failure,errors,bad.complete,bad.naturalWidth]);
  return JSON.stringify(result);
})()
