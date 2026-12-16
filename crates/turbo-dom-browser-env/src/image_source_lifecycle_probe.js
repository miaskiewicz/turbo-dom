(async () => {
  const canvas = document.createElement('canvas');
  canvas.width = 2; canvas.height = 1;
  const ctx = canvas.getContext('2d');
  const url = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAD0lEQVQImWP4z8Dwn4EBAAD//wMAH+0E/URkGKwAAAAASUVORK5CYII=';
  const result = [];
  for (const kind of ['src', 'same', 'set', 'attr', 'node', 'ns', 'remove', 'empty']) {
    const image = new Image(); image.src = url;
    if (typeof __imageStateTest !== 'undefined') {
      __imageStateTest.setState(image, {complete:true,naturalWidth:2,naturalHeight:1,currentSrc:url});
      __canvasImageTest.setImageSourcePixels(image,2,1,new Uint8Array([255,0,0,255,0,0,0,0]));
    } else await image.decode();
    const saved = ctx.createPattern(image,'repeat');
    if (kind === 'src') image.src='data:x';
    if (kind === 'same') image.src=url;
    if (kind === 'set') image.setAttribute('src','data:x');
    if (kind === 'attr') image.getAttributeNode('src').value='data:x';
    if (kind === 'node') { const a=document.createAttribute('src');a.value='data:x';image.setAttributeNode(a); }
    if (kind === 'ns') image.setAttributeNS('urn:x','src','data:x');
    if (kind === 'remove') image.removeAttribute('src');
    if (kind === 'empty') image.src='';
    result.push([kind,image.complete,image.naturalWidth,image.currentSrc===url,!!ctx.createPattern(image,'repeat'),!!saved]);
  }
  return JSON.stringify(result);
})()
