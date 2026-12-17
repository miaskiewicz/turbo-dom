(() => {
    const results = [];
    for (const label of ['utf-16le', 'utf-16be']) {
        const unit = n => label === 'utf-16le' ? [n & 255, n >> 8] : [n >> 8, n & 255];
        const bytes = units => new Uint8Array(units.flatMap(unit));
        function run(chunks, ignoreBOM = false) {
            const decoder = new TextDecoder(label, {fatal: true, ignoreBOM});
            return chunks.map((chunk, index) => {
                try { return decoder.decode(chunk, {stream: index < chunks.length - 1}); }
                catch (error) { return error.name; }
            });
        }
        const broken = bytes([65, 0xd800, 66]);
        for (const split of [2, 3, 4, 5]) {
            results.push(run([broken.slice(0, split), broken.slice(split), bytes([67])]));
        }
        const bom = bytes([0xfeff, 67]);
        for (const prefix of [[], [65], [0xfeff]]) {
            for (const ignoreBOM of [false, true]) {
                results.push(run([bytes(prefix), bytes([0xfeff, 0xd800, 66, 88, 89]),
                    bom.slice(0, 1), bom.slice(1)], ignoreBOM));
            }
        }
        results.push(run([bytes([0xd800, 0xd800]), bytes([0xdc00, 67])]));
        results.push(run([bytes([0xdc00, 67]).slice(0, 3), bytes([67]).slice(1)]));
        results.push(run([bytes([0xd800]), bytes([0xdc00, 67])]));
        results.push(run([bytes([0xd800, 66])]));
        results.push(run([bytes([65]), bytes([0xdc00]), bytes([0xdc00]), bytes([68])]));
    }
    const sjis = new TextDecoder('shift_jis', {fatal: true});
    try { sjis.decode(Uint8Array.of(130, 32), {stream: true}); }
    catch (error) { results.push([error.name, sjis.decode(Uint8Array.of(65))]); }
    return JSON.stringify(results);
})()
