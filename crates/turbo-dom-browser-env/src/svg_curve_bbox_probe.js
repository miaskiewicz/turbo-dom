(async () => {
	const n = "http://www.w3.org/2000/svg",
		s = document.createElementNS(n, "svg"),
		p = document.createElementNS(n, "path");
	document.body.appendChild(s);
	s.appendChild(p);
	const out = [];
	for (let mode = 0; mode < 2; mode++)
		for (let i = 0; i < 30; i++) {
			const k = i + 1,
				v = [
					(((k * 37) % 201) - 100) / 64,
					(((k * 59) % 203) - 101) / 64,
					(((k * 71) % 251) - 125) / 64,
					(((k * 97) % 257) - 128) / 64,
					(((k * 107) % 307) - 153) / 64,
					(((k * 137) % 311) - 155) / 64,
					(((k * 149) % 401) - 200) / 64,
					(((k * 163) % 409) - 204) / 64,
				];
			const d =
				mode === 0
					? `M${v[0]} ${v[1]} C${v[2]} ${v[3]} ${v[4]} ${v[5]} ${v[6]} ${v[7]}`
					: mode === 1
						? `M${v[0]} ${v[1]} Q${v[2]} ${v[3]} ${v[4]} ${v[5]}`
						: `M${v[0]} ${v[1]} A${1 + Math.abs(v[2])} ${1 + Math.abs(v[3])} ${k * 7} ${k % 2} ${(k >> 1) % 2} ${v[6]} ${v[7]}`;
			p.setAttribute("d", d);
			const b = p.getBBox();
			out.push([d, b.x, b.y, b.width, b.height]);
		}
	for (const d of [
		"M0 0 C0 100 100 100 100 0 L200 0 C200 100 300 100 300 0 Z",
		"m.015625 .078125 q.1 .2 .3 .4 t.5 .6 c.1 .2 .3 .4 .5 .6 s-.7 .8 -.9 1.1",
		"M0 0 C100 100 -100 100 0 0 Z",
		"M1 1 C1 1 1 1 1 1 L2 2",
		"M0 0 L1 1 Q2 4 5 1 T10 0",
        "M0 0 C0 0 0 0 0 0",
        "M0 0 Q0 0 0 0",
        "M0 0 C1e-40 1e-40 -1e-40 -1e-40 0 0",
        "M100000 100000 C99999 -99999 -99999 99999 -100000 -100000",
        "M0 0 C100 100 -100 -100 0 0",
        "M0 0 Q100 100 0 0",
	]) {
		p.setAttribute("d", d);
		const b = p.getBBox();
		out.push([d, b.x, b.y, b.width, b.height]);
	}
	const group = document.createElementNS(n, "g");
	const rect = document.createElementNS(n, "rect");
	rect.setAttribute("x", "-1.25");
	rect.setAttribute("y", "-0.75");
	rect.setAttribute("width", "0.5");
	rect.setAttribute("height", "0.5");
	s.appendChild(group);
	group.appendChild(p);
	group.appendChild(rect);
	for (let i = 0; i < 20; i++) {
		const k = i + 1,
			v = [
				(((k * 37) % 201) - 100) / 64,
				(((k * 59) % 203) - 101) / 64,
				(((k * 71) % 251) - 125) / 64,
				(((k * 97) % 257) - 128) / 64,
				(((k * 107) % 307) - 153) / 64,
				(((k * 137) % 311) - 155) / 64,
				(((k * 149) % 401) - 200) / 64,
				(((k * 163) % 409) - 204) / 64,
			];
		const d = `M${v[0]} ${v[1]} C${v[2]} ${v[3]} ${v[4]} ${v[5]} ${v[6]} ${v[7]}`;
		p.setAttribute("d", d);
		const b = group.getBBox();
		out.push([d, b.x, b.y, b.width, b.height]);
	}
	s.remove();
	return JSON.stringify(out);
})();
