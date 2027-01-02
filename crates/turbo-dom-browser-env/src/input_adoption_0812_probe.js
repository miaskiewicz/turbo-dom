(() => {
  const rows=[],frame=document.createElement('iframe');document.body.append(frame);
  const foreign=frame.contentWindow;
  const getter=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'indeterminate').get;
  const foreignGetter=Object.getOwnPropertyDescriptor(foreign.HTMLInputElement.prototype,'indeterminate').get;
  for(const type of ['radio','checkbox','text'])for(const flag of [false,true])for(const how of ['adopt','append','subtree','frame','roundtrip']){
    const input=document.createElement('input');input.type=type;input.indeterminate=flag;
    const holder=document.createElement('div');holder.append(input);document.body.append(holder);
    const target=how==='frame'?foreign.document:document.implementation.createHTMLDocument('');
    let same;
    if(how==='adopt')same=target.adoptNode(input)===input;
    else if(how==='subtree')same=target.adoptNode(holder)===holder;
    else same=target.body.appendChild(input)===input;
    const detachedFlag=input.indeterminate;
    if(how==='subtree')target.body.append(holder);
    else if(how==='adopt')target.body.append(input);
    const targetFlag=getter.call(input),borrowedFlag=foreignGetter.call(input);
    const targetOwner=input.ownerDocument===target;
    if(how==='roundtrip')document.body.append(input);
    const finalFlag=input.indeterminate;
    rows.push({type,flag,how,same,detachedFlag,targetFlag,borrowedFlag,targetOwner,finalFlag,back:how!=='roundtrip'||input.ownerDocument===document});
    input.indeterminate=false;input.remove();holder.remove();
  }
  frame.remove();return JSON.stringify(rows);
})()
