(async () => {
  const error = fn => {try {return fn()} catch(e){return e.name}};
  const settle = async fn => {try {await fn();return 'ok'}catch(e){return e.name}};
  const frame=document.createElement('iframe');document.body.append(frame);
  const child=frame.contentWindow, foreign=child.screen, orientation=foreign.orientation;
  const width=Object.getOwnPropertyDescriptor(Screen.prototype,'width').get;
  const orientationGetter=Object.getOwnPropertyDescriptor(Screen.prototype,'orientation').get;
  const angle=Object.getOwnPropertyDescriptor(ScreenOrientation.prototype,'angle').get;
  const type=Object.getOwnPropertyDescriptor(ScreenOrientation.prototype,'type').get;
  const handler=Object.getOwnPropertyDescriptor(ScreenOrientation.prototype,'onchange');
  const windowGetter=Object.getOwnPropertyDescriptor(window,'screen').get;
  let calls=0;const listener=function(){calls++;};
  const out={
    width:error(()=>width.call(foreign)===foreign.width),
    orientation:error(()=>orientationGetter.call(foreign)===orientation),
    angle:error(()=>angle.call(orientation)===orientation.angle),
    type:error(()=>type.call(orientation)===orientation.type),
    windowScreen:error(()=>windowGetter.call(child)===foreign),
    forged:error(()=>width.call(Object.create(child.Screen.prototype))),
    handler:error(()=>{handler.set.call(orientation,listener);orientation.dispatchEvent(new child.Event('change'));return handler.get.call(orientation)===listener&&orientation.onchange===listener&&calls===1}),
  };
  out.foreignLock=await settle(()=>ScreenOrientation.prototype.lock.call(orientation,'any'));
  const fs=[];for(const value of [foreign,Object.create(child.Screen.prototype)]) {try {await document.body.requestFullscreen({screen:value});fs.push(false)}catch(e){fs.push(e.message.includes("Failed to convert value to 'Screen'"))}}
  out.fullscreen=fs;
  frame.remove();
  out.detachedLock=await settle(()=>ScreenOrientation.prototype.lock.call(orientation,'any'));
  out.detachedUnlock=error(()=>{ScreenOrientation.prototype.unlock.call(orientation);return 'ok'});
  const outer=document.createElement('div'),nested=document.createElement('iframe');outer.append(nested);document.body.append(outer);
  const retained=nested.contentWindow.screen.orientation;outer.remove();
  out.ancestorLock=await settle(()=>retained.lock('any'));
  return JSON.stringify(out);
})()
