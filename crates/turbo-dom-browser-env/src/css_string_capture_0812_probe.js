(() => {
  document.body.innerHTML='<style>@media (min-width: 1px), print {#probe{width:10px}} @supports (display: grid) {#probe{height:5px}}</style><div id=probe></div>';
  const sheet=document.styleSheets[0],original=Object.getOwnPropertyDescriptor(globalThis,'String'),rows=[];
  const read=()=>[sheet.cssRules[0].conditionText,sheet.cssRules[0].media.mediaText,sheet.cssRules[1].conditionText];
  for(const accessor of [false,true]){
    const before=read();let reads=0,after=null,error=null;
    const fail=()=>{reads++;throw Error('guest String called')};
    try{
      Object.defineProperty(globalThis,'String',accessor?{configurable:true,get:fail}:{configurable:true,writable:true,value:fail});
      try{after=read()}catch(caught){error=caught.message}
    }finally{Object.defineProperty(globalThis,'String',original)}
    rows.push({accessor,before,after,error,reads});
  }
  return JSON.stringify(rows);
})()
