(window => {
 const results=[];
 for(const type of ['checkbox','radio']) for(const attached of [false,true]) for(const move of ['none','remove','append']) {
 const input=window.document.createElement('input'); input.type=type;
 if(attached)window.document.body.append(input);
 let events=[]; for(const name of ['click','input','change'])input.addEventListener(name,()=>events.push(name));
 input.addEventListener('click',()=>{if(move==='remove')input.remove();if(move==='append')window.document.body.append(input)});
 input.click();results.push({type,attached,move,checked:input.checked,events});input.remove();
 }
 return results;
})
