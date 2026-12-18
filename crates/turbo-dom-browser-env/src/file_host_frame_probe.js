(async () => {
  const frame = document.createElement('iframe'); document.body.appendChild(frame);
  const child = frame.contentWindow, foreign = new child.File([new Uint8Array([0,255,42])], 'foreign.bin');
  const local = new File(['abc'], 'local.txt'), a = new FormData(), b = new child.FormData();
  a.append('f', foreign); b.append('f', local);
  const nested = child.document.createElement('iframe'); child.document.body.appendChild(nested);
  const inner = nested.contentWindow, deep = new inner.File(['z'], 'deep.txt');
  const bytes = Array.from(await foreign.bytes());
  const initial = [
    child.File !== File, child.FormData !== FormData,
    a.get('f') === foreign, b.get('f') === local,
    foreign instanceof child.File, foreign instanceof File,
    local instanceof File, local instanceof child.File,
    bytes, deep.name
  ];
  const previousFile = child.File;
  frame.remove(); document.body.appendChild(frame);
  const fresh = frame.contentWindow;
  return JSON.stringify([...initial, fresh !== child, fresh.File !== previousFile, new fresh.File(['q'], 'fresh').name, foreign.name]);
})()
