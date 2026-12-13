(async () => {
	const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	document.body.appendChild(svg);
	const out = [];
	for (const value of [
		"0,,0,200,100",
		"0\u00a00 200 100",
		"0,0,200,100",
		"0 0 200 100,",
		"0 0 200. 100",
		"0\f0 200 100",
	]) {
		svg.setAttribute("viewBox", value);
		const box = svg.viewBox.baseVal;
		out.push({ value, box: [box.x, box.y, box.width, box.height] });
	}
	svg.remove();
	return JSON.stringify(out);
})();
