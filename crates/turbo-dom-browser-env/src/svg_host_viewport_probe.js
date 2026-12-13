(async () => {
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	svg.setAttribute("width", "400");
	svg.setAttribute("height", "100");
	document.body.appendChild(svg);
	const path = document.createElementNS(svg.namespaceURI, "path");
	svg.appendChild(path);
	path.setAttribute("d", "M0 10 H200");
	path.setAttribute(
		"style",
		"stroke:black;stroke-width:4;stroke-dasharray:10% 10%",
	);
	const xs = [5, 20, 30, 40, 60, 80, 100, 120, 140, 160, 180];
	const out = [];
	for (const [name, viewBox] of [
		["no-viewbox", null],
		["invalid-viewbox", "0,,0,200,100"],
		["valid-viewbox", "0 0 200 100"],
		["zero-viewbox", "0 0 0 100"],
		["underflow-viewbox", "0 0 1e-50 100"],
	]) {
		if (viewBox === null) svg.removeAttribute("viewBox");
		else svg.setAttribute("viewBox", viewBox);
		out.push({ name, hits: xs.map((x) => path.isPointInStroke({ x, y: 10 })) });
	}
	svg.setAttribute("viewBox", "0 0 200 100");
	const inner = document.createElementNS(svg.namespaceURI, "svg");
	svg.appendChild(inner);
	inner.appendChild(path);
	for (const [name, width, height, style = ""] of [
		["nested-absolute", "80", "60"],
		["nested-percent", "50%", "50%"],
		["nested-auto", "", ""],
		["nested-zero", "0", "60"],
		["nested-calc", "calc(50%)", "60"],
		["nested-negative", "-20", "60"],
		["nested-invalid", "12.", "60"],
		["nested-nbsp", "12px\u00a0", "60"],
		["nested-underflow", "1e-50", "60"],
		["nested-overflow", "1e39", "60"],
		["nested-style", "80", "60", "width:40px;height:20px"],
		["nested-style-auto", "80", "60", "width:auto;height:auto"],
		["nested-variable", "80", "60", "--w:25%;width:var(--w);height:40px"],
	]) {
		inner.setAttribute("style", style);
		if (width) inner.setAttribute("width", width);
		else inner.removeAttribute("width");
		if (height) inner.setAttribute("height", height);
		else inner.removeAttribute("height");
		out.push({ name, hits: xs.map((x) => path.isPointInStroke({ x, y: 10 })) });
	}
	svg.remove();
	return JSON.stringify(out);
})();
