(async () => {
	let n = "http://www.w3.org/2000/svg",
		s = document.createElementNS(n, "svg"),
		p = document.createElementNS(n, "path");
	document.body.appendChild(s);
	s.appendChild(p);
	let out = [];
	for (let i = 0; i < 200; i++) {
		let k = i + 1,
			v = [
				((k * 37) % 201) - 100,
				((k * 59) % 203) - 101,
				10 + ((k * 71) % 80),
				10 + ((k * 97) % 90),
				(k * 107) % 180,
				k % 2,
				(k >> 1) % 2,
				((k * 149) % 201) - 100,
				((k * 163) % 203) - 101,
			];
		let d = `M${v[0]} ${v[1]} A${v[2]} ${v[3]} ${v[4]} ${v[5]} ${v[6]} ${v[7]} ${v[8]}`;
		p.setAttribute("d", d);
		let len = p.getTotalLength();
		out.push([
			v,
			len,
			[0, 0.25, 0.5, 0.75, 1].map((f) => {
				let q = p.getPointAtLength(len * f);
				return [q.x, q.y];
			}),
		]);
	}
	for (let i = 0; i < 30; i++) {
		let k = i + 1,
			v = [
				(((k * 37) % 201) - 100) / 64,
				(((k * 59) % 203) - 101) / 64,
				1 + ((k * 71) % 80) / 64,
				1 + ((k * 97) % 90) / 64,
				(k * 107) % 180,
				k % 2,
				(k >> 1) % 2,
				(((k * 149) % 201) - 100) / 64,
				(((k * 163) % 203) - 101) / 64,
			];
		let d = `M${v[0]} ${v[1]} A${v[2]} ${v[3]} ${v[4]} ${v[5]} ${v[6]} ${v[7]} ${v[8]}`;
		p.setAttribute("d", d);
		let len = p.getTotalLength();
		out.push([
			v,
			len,
			[0, 0.25, 0.5, 0.75, 1].map((f) => {
				let q = p.getPointAtLength(len * f);
				return [q.x, q.y];
			}),
		]);
	}
	for (let d of [
		"M0 0 A50 50 0 01100 0",
		"M0 0 A-50 50 0 0 1 100 0",
		"M0 0 A50 -50 0 0 1 100 0",
		"M0 0 A+50 50 0 0 1 100 0",
		"M0 0 A1e-40 1e-40 0 0 1 1 1",
		"M0 0 A1e-20 1e-20 0 0 1 1 1 L10 0",
		"M0 0 A1e-20 1e-20 0 0 1 1 1 l9 -1",
		"M0 0 A1e-20 1e-20 0 0 1 1 1 s2 3 4 5",
		"M0 0 A50 50 0 01100 0 50 50 0 00200 0",
		"M2 3 L4 3 A1e-20 1e-20 0 0 1 1 1 L10 0",
		"M0 0 A1e-20 1e-20 0 0 1 1 1 M4 0 L10 0",
		"M0 0 A1e-50 1e-50 0 0 1 1 1 L10 0",
		"M0 0 A1e-20 1e-20 0 1 0 1 1",
		"M0 0 A20 30 100000 1 0 40 20",
		"M0 0 A20 30 -100000 0 1 40 20",
		"M53 -28 A35 25 165 1 1 -76 -92 s.1 .2 .3 .4",
		"M0 0 A50 50 0 0 1 100 0 q.1 .2 .3 .4 t.5 .6",
		"m.015625 .078125 a1.5 2.25 30 1 0 3.125 -4.5",
		"M0 0 A0 10 0 0 1 5 5",
		"M0 0 A10 0 0 1 1 5 5",
		"M2 3 A10 10 0 1 1 2 3",
		"M0 0 A50 50 0 0 1 100 0 A50 50 0 0 1 0 0",
		"M0 0 A50 30 45 1 0 50 50 C1 1 2 2 3 3",
		"M-0 -0 A0 0 0 0 0 0 0",
	]) {
		p.setAttribute("d", d);
		let len = p.getTotalLength();
		out.push([
			d,
			len,
			[0, 0.25, 0.5, 0.75, 1].map((f) => {
				let q = p.getPointAtLength(len * f);
				return [q.x, q.y];
			}),
		]);
	}
	s.remove();
	return JSON.stringify(out);
})();
