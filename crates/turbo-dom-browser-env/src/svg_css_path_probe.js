(async () => {
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	document.body.appendChild(svg);
	const p = document.createElementNS(svg.namespaceURI, "path");
	p.setAttribute("d", "M0 0 H10");
	p.setAttribute("stroke", "black");
	p.setAttribute("stroke-width", "4");
	svg.appendChild(p);
	const style = document.createElement("style");
	document.head.appendChild(style);
	const cases = [
		["attribute", "", "", ""],
		["stylesheet", "", 'path { d:path("M0 0 H50") }', ""],
		["inline", 'd:path("M0 0 H30")', 'path { d:path("M0 0 H50") }', ""],
		[
			"important-sheet",
			'd:path("M0 0 H30")',
			'path { d:path("M0 0 H50") !important }',
			"",
		],
		["none", "d:none", "", ""],
		["initial", "d:initial", "", ""],
		["unset", "d:unset", "", ""],
		["revert", "d:revert", "", ""],
		["revert-layer", "d:revert-layer", "", ""],
		["inherit-default", "d:inherit", "", ""],
		["inherit-parent", "d:inherit", "", 'd:path("M0 0 H60")'],
		["escaped", String.raw`d:path("M0 0 H\35 0")`, "", ""],
		["invalid", "d:garbage", "", ""],
		["variable", '--p:path("M0 0 H40");d:var(--p)', "", ""],
		["missing-variable", "d:var(--absent)", "", ""],
		["nested-variable", '--a:var(--b);--b:path("M0 0 H70");d:var(--a)', "", ""],
		["fallback-variable", 'd:var(--absent,path("M0 0 H45"))', "", ""],
		["cycle-fallback", '--a:var(--a);d:var(--a,path("M0 0 H35"))', "", ""],
		["invalid-variable", "--a:red;d:var(--a)", "", ""],
		["inherited-variable", "d:var(--p)", "", '--p:path("M0 0 H80")'],
		["sheet-variable", "d:var(--p)", 'path{--p:path("M0 0 H90")}', ""],
	];
	const out = [];
	for (const [name, inline, sheet, parent] of cases) {
		p.setAttribute("style", inline);
		style.textContent = sheet;
		svg.setAttribute("style", parent);
		let length;
		try {
			length = p.getTotalLength();
		} catch (e) {
			length = e.name;
		}
		let point;
		try {
			const x = p.getPointAtLength(15);
			point = [x.x, x.y];
		} catch (e) {
			point = e.name;
		}
		const box = p.getBBox();
		out.push({
			name,
			length,
			point,
			box: [box.x, box.y, box.width, box.height],
			hit: p.isPointInStroke({ x: 20, y: 0 }),
		});
	}
	style.remove();
	svg.remove();
	return JSON.stringify(out);
})();
