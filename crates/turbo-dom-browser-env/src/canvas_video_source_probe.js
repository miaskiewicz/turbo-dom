// A real decoded video frame from Chrome's local canvas capture stream.
(async () => {
  const canvas=document.createElement('canvas');canvas.width=canvas.height=1;
  const source=canvas.getContext('2d');source.fillStyle='#090807';source.fillRect(0,0,1,1);
  const video=document.createElement('video');video.muted=true;
  const stream=canvas.captureStream(30);video.srcObject=stream;
  try {
    await video.play();
    if(video.readyState<2)throw new Error('Video has no decoded frame');
    const output=document.createElement('canvas');output.width=2;output.height=1;
    const ctx=output.getContext('2d');ctx.fillStyle=ctx.createPattern(video,'repeat');ctx.fillRect(0,0,2,1);
    return JSON.stringify(Array.from(ctx.getImageData(0,0,2,1).data));
  } finally {video.pause();for(const track of stream.getTracks())track.stop();}
})()
