(async () => {
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	document.body.appendChild(svg);
	const cases = [];
	for (const tag of ["path", "line"]) {
		const element = document.createElementNS(svg.namespaceURI, tag);
		if (tag === "path") element.setAttribute("d", "M0 10 H100");
		else {
			element.setAttribute("y1", "10");
			element.setAttribute("y2", "10");
			element.setAttribute("x2", "100");
		}
		element.setAttribute(
			"style",
			"stroke:black;stroke-width:4;stroke-dasharray:10 10",
		);
		svg.appendChild(element);
		for (const length of [
			"missing",
			"50",
			"100",
			"200",
			"0",
			"-1",
			"invalid",
			"50junk",
			"1e100",
			"1e-100",
		]) {
			if (length === "missing") element.removeAttribute("pathLength");
			else element.setAttribute("pathLength", length);
			cases.push([
				tag,
				length,
				element.getTotalLength(),
				[2, 7, 12, 17, 22, 27, 32, 37, 42, 47].map((x) =>
					element.isPointInStroke({ x, y: 10 }),
				),
			]);
		}
		element.setAttribute("pathLength", "50");
		element.style.strokeDashoffset = "5";
		cases.push([
			tag,
			"offset",
			element.getTotalLength(),
			[2, 7, 12, 17, 22, 27, 32, 37, 42, 47].map((x) =>
				element.isPointInStroke({ x, y: 10 }),
			),
		]);
		svg.removeChild(element);
	}
	svg.remove();
	return JSON.stringify(cases);
})();
