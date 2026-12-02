(() => {
  const host=document.createElement('div');host.innerHTML='<label for=x id=l></label><input id=x>';document.body.append(host);
  const input=host.querySelector('input'), rows=[];
  const define=Object.defineProperty;
  for(const name of ['get','set']) {
    const saved=Object.getOwnPropertyDescriptor(Object.prototype,name);
    let calls=0,error=null,labels;
    try {
      define(Object.prototype,name,{__proto__:null,configurable:true,get(){calls++;throw new Error('author descriptor getter');}});
      labels=input.labels;
    }catch(e){error=e.message;}
    finally{delete Object.prototype[name];if(saved)define(Object.prototype,name,saved);}
    rows.push({name,calls,error,labels:Array.from(labels??[],label=>label.id)});
  }
  host.remove();return rows;
})()
