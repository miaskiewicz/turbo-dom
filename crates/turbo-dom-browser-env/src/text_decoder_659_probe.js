(() => {
  const capture = (fn) => { try { return fn(); } catch (e) { return e.name; } };
  const decode = (label, bytes, options) => new TextDecoder(label, options).decode(Uint8Array.from(bytes));
  const labels = ['UTF-16LE','utf-16be','windows-1252','Shift_JIS','iso-8859-1','replacement','unknown'];
  const result = { labels: labels.map(label => capture(() => new TextDecoder(label).encoding)) };
  result.values = [decode('utf-16le',[65,0]), decode('utf-16be',[0,65]), decode('windows-1252',[233,128]), decode('Shift_JIS',[130,160]), decode('utf-16le',[255,254,65,0]), decode('utf-16be',[254,255,0,65]), decode('utf-16le',[255,254,65,0],{ignoreBOM:true})];
  result.malformed = [decode('utf-16le',[65]), capture(() => decode('utf-16le',[65],{fatal:true})), decode('Shift_JIS',[130]), capture(() => decode('Shift_JIS',[130],{fatal:true}))];
  const stream = new TextDecoder('utf-16le');
  result.stream = [stream.decode(Uint8Array.of(255),{stream:true}),stream.decode(Uint8Array.of(254,65),{stream:true}),stream.decode(Uint8Array.of(0)),stream.decode(Uint8Array.of(66,0))];
  const order=[]; capture(() => new TextDecoder({toString(){order.push('label');return 'nope'}},{get fatal(){order.push('fatal');return true},get ignoreBOM(){order.push('ignoreBOM');return false}}));
  result.order=order;
  const inputOrder=[]; result.brand = capture(() => new TextDecoder().decode({}, {get stream(){inputOrder.push('stream');return true}})); result.inputOrder=inputOrder;
  result.view=decode('windows-1252', [128]);
  return JSON.stringify(result);
})()
