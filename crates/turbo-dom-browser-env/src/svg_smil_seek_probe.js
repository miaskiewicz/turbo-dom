(() => {
	const ns = "http://www.w3.org/2000/svg";
	const svg = document.createElementNS(ns, "svg");
	const rect = document.createElementNS(ns, "rect");
	const x = document.createElementNS(ns, "animate");
	const width = document.createElementNS(ns, "animate");
	rect.setAttribute("x", "5");
	rect.setAttribute("y", "4");
	rect.setAttribute("width", "10");
	rect.setAttribute("height", "10");
	for (const [node, name, from, to, fill] of [
		[x, "x", "10", "110", "freeze"],
		[width, "width", "20", "60", "remove"],
	]) {
		node.setAttribute("attributeName", name);
		node.setAttribute("from", from);
		node.setAttribute("to", to);
		node.setAttribute("dur", "2s");
		node.setAttribute("fill", fill);
		rect.appendChild(node);
	}
	svg.appendChild(rect);
	document.body.appendChild(svg);
	svg.pauseAnimations();
	const read = (time) => {
		svg.setCurrentTime(time);
		const box = rect.getBBox(),
			style = getComputedStyle(rect);
		return [
			svg.getCurrentTime(),
			rect.x.baseVal.value,
			rect.x.animVal.value,
			rect.width.baseVal.value,
			rect.width.animVal.value,
			style.x,
			style.width,
			box.x,
			box.width,
		];
	};
	const samples = [0, 0.5, 1, 2, 3, 0.5].map(read);
	rect.style.x = "19px";
	const css = read(1);
	rect.style.setProperty("x", "25px", "important");
	const important = read(1);
	x.setAttribute("to", "210");
	const changed = read(1);
	const negative = read(-1);
	const decimals = [];
	for (const [from, to, time] of [
		[0.1, 100.1, 0.3],
		[123.456, 987.654, 0.123],
		[-200.125, 7.99, 0.77],
	]) {
		x.setAttribute("from", from);
		x.setAttribute("to", to);
		svg.setCurrentTime(time);
		decimals.push([svg.getCurrentTime(), rect.x.animVal.value]);
	}

	const large = [1e10, 1e15, 3.4e38].map((time) => {
		svg.setCurrentTime(time);
		return svg.getCurrentTime();
	});
	svg.remove();
	return { samples, css, important, changed, negative, decimals, large };
})();
