// One owned JavaScript global per module realm. Never exposed on Window.
const realmGlobal=globalThis,OwnedTypeError=TypeError;
let pending=null, used=false,ordinary=false;
function requireAvailable(create) {
  if(typeof create!=='function'||pending||used||ordinary)throw new OwnedTypeError('Owned global Window unavailable');
}
export function withOwnedGlobalWindow(create) {
  requireAvailable(create);
  const request={target:realmGlobal,creating:false,claimed:false,close:null};
  pending=request;
  try {
    const environment=create();
    if(!request.claimed||!request.close||environment?.window!==realmGlobal)throw new OwnedTypeError('Owned global Window was not created');
    return {environment,close:request.close};
  } catch(error) {request.close?.();throw error;}
  finally {pending=null;}
}
export function takeOwnedGlobalWindow() {
  if(!pending){if(used)throw new OwnedTypeError('Owned global Window isolate cannot be reused');ordinary=true;return null;}
  const request=pending;
  if(request.claimed)throw new OwnedTypeError('Owned global Window already claimed');
  request.claimed=true;used=true;
  return request;
}
export function admitEnvironmentCreation() {
  if(pending){if(pending.creating||pending.claimed)throw new OwnedTypeError('Owned global Window creation reentered');pending.creating=true;}
  else {if(used)throw new OwnedTypeError('Owned global Window isolate cannot be reused');ordinary=true;}
}
