export const NESTED_FRAME_PROOF_SOURCE=`(()=>{
  const windows=[],documents=[],frames=[];let parent=document;
  const accepted=doc=>{try{return doc.createProcessingInstruction('�','').target==='�'}catch(error){if(error.name!=='InvalidCharacterError')throw error;return false}};
  const mode=accepted(document);
  for(let i=0;i<4;i++){
    const frame=parent.createElement('iframe');parent.body.appendChild(frame);
    const child=frame.contentWindow,doc=frame.contentDocument;
    if(!child||!doc||doc===parent||child.document!==doc||doc.defaultView!==child||child.frameElement!==frame||child.eval('Object')!==child.Object||windows.some(other=>other===child||other.Node===child.Node||other.Object===child.Object)||child.Node===Node||child.Object===Object||accepted(doc)!==mode)throw Error('Nested frame realm control failed');
    frames.push(frame);windows.push(child);documents.push(doc);parent=doc;
  }
  const retained=parent.createElement('p');parent.body.appendChild(retained);
  frames[0].remove();
  if(frames[0].isConnected||!retained.isConnected||retained.ownerDocument!==documents[3]||!frames[1].isConnected||!frames[2].isConnected||!frames[3].isConnected)throw Error('Retained nested document connectivity failed');
  globalThis.__wptNestedFrameProof={levels:4,distinctRealms:true,modeInherited:true,retainedConnected:true};
})();`;
