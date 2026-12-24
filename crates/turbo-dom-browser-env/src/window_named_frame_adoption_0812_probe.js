(async () => {
  const frame=document.createElement('iframe'),carrier=document.createElement('iframe');frame.name='adoptionSeed0812';document.body.append(frame,carrier);
  const old=frame.contentWindow,peer=carrier.contentWindow;
  peer.document.body.append(frame);const current=frame.contentWindow;
  old.name='retiredAdoption0812';
  return JSON.stringify({newContext:current!==old,currentName:current.name,oldSetterRetargeted:peer.retiredAdoption0812===current,seedStillVisible:peer.adoptionSeed0812===current});
})()
