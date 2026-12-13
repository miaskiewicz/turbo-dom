(async () => {
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	svg.setAttribute("viewBox", "0 0 200 100");
	document.body.appendChild(svg);
	const path = document.createElementNS(svg.namespaceURI, "path");
	path.setAttribute("d", "M0 10 H200");
	svg.appendChild(path);
	const cases = [
		["numbers", "stroke-dasharray:10 10"],
		["px", "stroke-dasharray:10px 10px"],
		["em", "font-size:10px;stroke-dasharray:1em 1em"],
		["percent", "stroke-dasharray:10% 10%"],
		["mixed", "font-size:10px;stroke-dasharray:1em 5%"],
		["calc", "font-size:10px;stroke-dasharray:calc(0.5em + 5px) 10px"],
		[
			"offset-em",
			"font-size:10px;stroke-dasharray:10px 10px;stroke-dashoffset:0.5em",
		],
		["offset-percent", "stroke-dasharray:10px 10px;stroke-dashoffset:5%"],
		["path-length", "font-size:10px;stroke-dasharray:1em 1em"],
		["variable", "--dash:1em 1em;font-size:10px;stroke-dasharray:var(--dash)"],
		["variable-fallback", "stroke-dasharray:var(--missing,10px 10px)"],
		["variable-missing", "stroke-dasharray:var(--missing)"],
		[
			"variable-offset",
			"--offset:5px;stroke-dasharray:10px 10px;stroke-dashoffset:var(--offset)",
		],
		[
			"variable-inherit",
			"stroke-dasharray:var(--missing)",
			"stroke-dasharray:10px 10px",
		],
	];
	const xs = [
		3, 8, 12, 17, 22, 27, 32, 37, 42, 47, 52, 57, 62, 67, 72, 77, 82, 87, 92,
		97,
	];
	const out = [];
	for (const [name, style, parentStyle = ""] of cases) {
		svg.setAttribute("style", parentStyle);
		path.setAttribute("style", `stroke:black;stroke-width:4;${style}`);
		if (name === "path-length") path.setAttribute("pathLength", "100");
		else path.removeAttribute("pathLength");
		out.push({ name, hits: xs.map((x) => path.isPointInStroke({ x, y: 10 })) });
	}
	svg.remove();
	return JSON.stringify(out);
})();
