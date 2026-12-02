(() => {
  const host=document.createElement('div');host.innerHTML='<label id=l><input id=x type=HIDDEN><input id=y></label>';document.body.append(host);
  const label=host.querySelector('label'), input=host.querySelector('[id=y]');
  const savedTest=RegExp.prototype.test, savedLower=String.prototype.toLowerCase, savedIterator=Array.prototype[Symbol.iterator];
  let hits=0,control,labels,created,error=null;
  const reject=()=>{hits++;throw new Error('author intrinsic ran');};
  try {
    RegExp.prototype.test=reject;created=document.createElement('div');
    String.prototype.toLowerCase=reject;Array.prototype[Symbol.iterator]=reject;
    control=label.control;labels=input.labels;
  }catch(e){error=e.message;}
  finally{RegExp.prototype.test=savedTest;String.prototype.toLowerCase=savedLower;Array.prototype[Symbol.iterator]=savedIterator;}
  const row={hits,error,created:created?.localName??null,control:control?.id??null,labels:Array.from(labels??[],item=>item.id)};
  host.remove();return row;
})()
