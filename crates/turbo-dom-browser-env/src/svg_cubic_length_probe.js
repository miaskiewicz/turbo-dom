(async () => {
	let n = "http://www.w3.org/2000/svg",
		s = document.createElementNS(n, "svg"),
		p = document.createElementNS(n, "path");
	document.body.appendChild(s);
	s.appendChild(p);
	let out = [];
	for (let i = 0; i < 30; i++) {
		let k = i + 1,
			v = [
				((k * 37) % 201) - 100,
				((k * 59) % 203) - 101,
				((k * 71) % 251) - 125,
				((k * 97) % 257) - 128,
				((k * 107) % 307) - 153,
				((k * 137) % 311) - 155,
				((k * 149) % 401) - 200,
				((k * 163) % 409) - 204,
			];
		let d = `M${v[0]} ${v[1]} C${v[2]} ${v[3]} ${v[4]} ${v[5]} ${v[6]} ${v[7]}`;
		p.setAttribute("d", d);
		let length = p.getTotalLength();
		out.push([
			v,
			length,
			[-1, 0, 0.1, 0.25, 0.5, 0.75, 1, 1.1].map((f) => {
				let q = p.getPointAtLength(length * f);
				return [q.x, q.y];
			}),
		]);
	}
	for (let i = 0; i < 30; i++) {
		let k = i + 1,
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
		let d = `M${v[0]} ${v[1]} C${v[2]} ${v[3]} ${v[4]} ${v[5]} ${v[6]} ${v[7]}`;
		p.setAttribute("d", d);
		let length = p.getTotalLength();
		out.push([
			v,
			length,
			[-1, 0, 0.1, 0.25, 0.5, 0.75, 1, 1.1].map((f) => {
				let q = p.getPointAtLength(length * f);
				return [q.x, q.y];
			}),
		]);
	}
	for (let i = 0; i < 30; i++) {
		let k = i + 1,
			v = [
				(((k * 37) % 201) - 100) / 64,
				(((k * 59) % 203) - 101) / 64,
				(((k * 71) % 251) - 125) / 64,
				(((k * 97) % 257) - 128) / 64,
				(((k * 107) % 307) - 153) / 64,
				(((k * 137) % 311) - 155) / 64,
			];
		let d = `M${v[0]} ${v[1]} Q${v[2]} ${v[3]} ${v[4]} ${v[5]}`;
		p.setAttribute("d", d);
		let length = p.getTotalLength();
		out.push([
			v,
			length,
			[-1, 0, 0.1, 0.25, 0.5, 0.75, 1, 1.1].map((f) => {
				let q = p.getPointAtLength(length * f);
				return [q.x, q.y];
			}),
		]);
	}
	for (const d of [
		"C0 100 100 100 100 0",
		"M0 0 C1e-40 1e-40 -1e-40 1e-40 0 0",
		"M0 0 C1e-50 1e-50 -1e-50 1e-50 0 0",
		"M0 0 C1.234567890123456789 0 1 1 2 0",
		"M0-1 C1-2 2-3 3-4",
		"M0 0 Q50 100 100 0",
		"m.015625 .078125 q.1 .2 .3 .4 t.5 .6",
		"M0 0 Q1 1 -1 0 T0 0",
		"M1e-6 0 C.078125e-3 123.456e-3 1.23456789012345e2 -3.2e-2 1e3 0",
		"m1e-20 1e-40 c1.5e-2 3e+3 999e-8 99999e-5 1e3 0 s1e2 -1e2 2e2 1e2",
		"M0 0 C.000001 .000001 -.000001 .000001 0 0",
		"m.015625 .078125 c.1 .2 .3 .4 .5 .6 s-.7 .8 -.9 1.1",
		"M0 0 L100 0 M200 0 C200 0 300 0 300 0",
		"M0 0 C0 100 100 100 100 0 M500 500",
		"M2 3 C2 3 2 3 2 3 M8 9 C8 109 108 109 108 9",
		"M0 0 C100 100 -100 100 0 0",
		"M0 0 C100 100 -100 -100 0 0",
		"M0 0 C100 0 -100 0 0 0",
		"m0 0 c0 100 100 100 100 0 s100 -100 100 0",
		"M20 -30 c40 50 -70 60 80 -20 h10 v-10 l-5 5 s-30 20 -40 30 z",
		"M99900 99900 c0 100 100 100 100 0",
		"M0 0 S50 100 100 0",
		"M0 0 C0 100 100 100 100 0",
		"M99900 99900 C99900 100000 100000 100000 100000 99900",
		"M-100000 -100000 C-100000 -99900 -99900 -99900 -99900 -100000",
		"M0 0 C1 1 -1 1 0 0",
		"M1 1 C1 1 1 1 1 1",
		"M99800 99800 C99800 99900 99900 99900 99900 99800 C99900 99900 100000 99900 100000 99800",
		"M0 0 C0 0 0 0 0 0",
		"M0 0 C0 100 100 100 100 0 L200 0 C200 100 300 100 300 0",
		"M0 0 C0 100 100 100 100 0 M200 0 C200 100 300 100 300 0",
		"M0 0 C0 100 100 100 100 0 Z",
	]) {
		p.setAttribute("d", d);
		let length = p.getTotalLength();
		out.push([
			d,
			length,
			[-1, 0, 0.1, 0.25, 0.5, 0.75, 1, 1.1].map((f) => {
				try {
					let q = p.getPointAtLength(length * f);
					return [q.x, q.y];
				} catch (e) {
					return e.name;
				}
			}),
		]);
	}
	for (let x of ["0", "-0"])
		for (let y of ["0", "-0"]) {
			let d = `M${x} ${y} C0 0 0 0 1 1`;
			p.setAttribute("d", d);
			let q = p.getPointAtLength(0);
			out.push([d, Object.is(q.x, -0), Object.is(q.y, -0)]);
		}
	s.remove();
	return JSON.stringify(out);
})();
