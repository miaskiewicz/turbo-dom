(async () => {
	const ns = "http://www.w3.org/2000/svg";
	const svg = document.createElementNS(ns, "svg"),
		group = document.createElementNS(ns, "g"),
		nested = document.createElementNS(ns, "g"),
		first = document.createElementNS(ns, "rect"),
		second = document.createElementNS(ns, "rect"),
		empty = document.createElementNS(ns, "rect");
	document.body.appendChild(svg);
	svg.appendChild(group);
	group.append(first, nested, empty);
	nested.appendChild(second);
	for (const [node, x, y, width, height] of [
		[first, 10, 20, 10, 20],
		[second, 100, 50, 10, 10],
		[empty, 500, 500, 0, 0],
	]) {
		node.setAttribute("x", x);
		node.setAttribute("y", y);
		node.setAttribute("width", width);
		node.setAttribute("height", height);
	}
	const read = (options) => {
		const b = group.getBBox(options);
		return [b.x, b.y, b.width, b.height];
	};
	let calls = 0;
	const initial = read(new Proxy({}, { get() { calls++; throw Error("getter"); } }));
	nested.style.display = "none";
	const hiddenChild = read();
	first.style.visibility = "hidden";
	const invisible = read();
	group.style.display = "none";
	const hiddenGroup = read();
	svg.style.display = "none";
	const hiddenViewport = read();
	svg.style.display = "";
	group.remove();
	const detached = read();
	svg.remove();
	return JSON.stringify({ initial, hiddenChild, invisible, hiddenGroup, hiddenViewport, detached, calls });
})();
