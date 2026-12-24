(() => {
  const rows = [];
  function run(label, chunks) {
    let decoder = new TextDecoder(label, {fatal: true});
    const other = new TextDecoder('utf-8', {fatal: true});
    other.decode(Uint8Array.of(0xc2), {stream: true});
    const actual = chunks.map((chunk, index) => {
      try { return decoder.decode(Uint8Array.from(chunk), {stream: index < chunks.length - 1}); }
      catch (error) {
        if (globalThis.__strictResetOracle) decoder = new TextDecoder(label, {fatal: true});
        return error.name;
      }
    });
    rows.push({label, chunks, actual, other:other.decode(Uint8Array.of(0xa2))});
  }
  for (const [label, chunks] of [
    ['utf-8', [[255,65],[66],[]]],
    ['utf-8', [[194,32],[65],[]]],
    ['utf-8', [[224,128,32],[65],[]]],
    ['utf-8', [[239,187,191,255,65],[239,187,191,66],[]]],
    ['utf-16le', [[0,220,65,0],[66,0],[]]],
    ['utf-16be', [[220,0,0,65],[0,66],[]]],
    ['shift_jis', [[130,32],[65],[]]],
    ['big5', [[129,32],[65],[]]],
    ['gbk', [[129,32],[65],[]]],
    ['euc-jp', [[161,32],[65],[]]],
  ]) run(label, chunks);
  const bytes = [27,40,66,27,40,66,65];
  for (let mask=0;mask<64;mask++) {
    const chunks=[];let chunk=[];
    for(let i=0;i<bytes.length;i++) {
      chunk.push(bytes[i]);
      if(i===bytes.length-1||(mask&(1<<i))) {chunks.push(chunk);chunk=[];}
    }
    chunks.push([66],[]);
    run('iso-2022-jp',chunks);
  }
  return JSON.stringify(rows);
})()
