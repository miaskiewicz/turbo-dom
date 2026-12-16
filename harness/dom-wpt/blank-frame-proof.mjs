// Host controls use a fresh frame, then restore the authored document.
export const BLANK_FRAME_PROOF_SOURCE = `(() => {
  const frame=document.createElement('iframe');document.body.appendChild(frame);
  const child=frame.contentWindow,doc=frame.contentDocument;
  if(!child||!doc)throw Error('Blank frame realm missing');
  const node=doc.createElement('p');node.textContent='retained-frame-node';doc.body.appendChild(node);
  const implementation=doc.implementation;
  const rootPi=(()=>{try{document.createProcessingInstruction('�','');return true}catch(e){if(e.name!=='InvalidCharacterError')throw e;return false}})();
  const childPi=(()=>{try{doc.createProcessingInstruction('�','');return true}catch(e){if(e.name!=='InvalidCharacterError')throw e;return false}})();
  const proof={
    independentWindow:child!==window,
    independentDocument:doc!==document,
    independentNode:child.Node!==Node,
    independentObject:child.Object!==Object,
    independentTypeError:child.TypeError!==TypeError,
    evalRealm:child.eval('Object')===child.Object,
    defaultView:doc.defaultView===child,
    frameElement:child.frameElement===frame,
    framesAlias:frames===window,
    framesIndex:frames[frames.length-1]===child,
    childConformance:childPi===rootPi,
    rootPiAccepted:rootPi,
  };
  frame.remove();
  proof.retainedNode=node.ownerDocument===doc&&node.parentNode===doc.body&&node.textContent==='retained-frame-node';
  proof.retainedImplementation=implementation.createHTMLDocument()!==null;
  proof.detachedContentNull=frame.contentDocument===null&&frame.contentWindow===null;
  for(const [name,value]of Object.entries(proof))if(name!=='rootPiAccepted'&&value!==true)throw Error('Blank frame control failed: '+name);
  globalThis.__wptBlankFrameProof=proof;
})();`;
