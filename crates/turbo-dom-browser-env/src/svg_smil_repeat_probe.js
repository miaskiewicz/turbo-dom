(() => {
	const ns = "http://www.w3.org/2000/svg",
		result = [];
	for (const attrs of [
		{ begin: "1s", repeatCount: "2", fill: "freeze" },
		{ begin: "-1s", repeatCount: "2", fill: "remove" },
		{ begin: "500ms", repeatCount: "indefinite", fill: "freeze" },
		{ repeatCount: "3", fill: "freeze" },
		{ repeatCount: "0", fill: "freeze" },
		{ values: "10;20;100", fill: "freeze" },
		{ values: "10;20;100", keyTimes: "0;.25;1", fill: "freeze" },
		{ values: "0.1;123.4567;1", keyTimes: "0;.3;1", fill: "freeze" },
		{ values: "10;20;100", calcMode: "discrete", fill: "freeze" },
		{
			values: "10;20;100",
			keyTimes: "0;.25;1",
			calcMode: "discrete",
			fill: "freeze",
		},
		{ calcMode: "discrete", fill: "freeze" },
		{ repeatCount: "2.5", fill: "freeze" },
		{ repeatCount: ".5", fill: "freeze" },
		{ repeatDur: "3s", fill: "freeze" },
		{ repeatCount: "0", repeatDur: "3s", fill: "freeze" },
		{ repeatCount: "indefinite", repeatDur: "3s", fill: "freeze" },
		{ repeatDur: "0s", fill: "freeze" },
		{ end: "1s", fill: "freeze" },
		{ begin: "2s", end: "1s", fill: "freeze" },
		{ begin: "1s", end: "2.5s", fill: "freeze" },
		{ end: "0s", fill: "freeze" },
		{ repeatCount: "indefinite", end: "5s", fill: "freeze" },
		{ dur: "2", begin: "1", repeatCount: "2", fill: "freeze" },
		{ dur: "00:02", begin: "00:01", repeatCount: "2", fill: "freeze" },
		{ dur: "00:00:02", begin: "00:00:01", repeatCount: "2", fill: "freeze" },
		{ dur: "2e0s", begin: "1e0s", repeatDur: "3e0s", fill: "freeze" },
		{ dur: "0.033min", begin: "0.005min", repeatCount: "2", fill: "freeze" },
		{ dur: "0.0005h", begin: "0.0001h", repeatDur: "3", fill: "freeze" },
		{ repeatCount: "2.333", dur: "1.3s", fill: "freeze" },
		{ repeatCount: "4", repeatDur: "0.9s", fill: "freeze" },
		{ begin: "0.125s", repeatCount: "0.333", fill: "remove" },
		{ from: "0.1", to: "1", repeatCount: "2", fill: "freeze" },
		{ from: "123.4567", to: "130.9991", repeatCount: "2", fill: "freeze" },
	]) {
		const root = document.createElementNS(ns, "svg"),
			rect = document.createElementNS(ns, "rect"),
			anim = document.createElementNS(ns, "animate");
		rect.setAttribute("x", "5");
		rect.setAttribute("width", "10");
		rect.setAttribute("height", "10");
		for (const [key, value] of Object.entries({
			attributeName: "x",
			from: "10",
			to: "110",
			dur: "2s",
			...attrs,
		}))
			anim.setAttribute(key, value);
		rect.appendChild(anim);
		root.appendChild(rect);
		document.body.appendChild(root);
		root.pauseAnimations();
		result.push(
			[0, 0.5, 1, 1.5, 2, 2.5, 3, 4, 5, 6, 7].map((time) => {
				root.setCurrentTime(time);
				return [
					rect.x.animVal.value,
					getComputedStyle(rect).x,
					rect.getBBox().x,
				];
			}),
		);
		root.remove();
	}
	const root = document.createElementNS(ns, "svg"),
		rect = document.createElementNS(ns, "rect"),
		smil = document.createElementNS(ns, "animate");
	for (const [k, v] of Object.entries({
		attributeName: "x",
		from: "0.1",
		to: "1",
		dur: "2s",
		fill: "freeze",
	}))
		smil.setAttribute(k, v);
	rect.setAttribute("width", "10");
	rect.setAttribute("height", "10");
	rect.appendChild(smil);
	root.appendChild(rect);
	document.body.appendChild(root);
	root.pauseAnimations();
	root.setCurrentTime(0.5);
	const retained = getComputedStyle(rect),
		read = () => [retained.x, rect.x.animVal.value, rect.getBBox().x];
	const before = read();
	const waapi = rect.animate([{ x: "2.5px" }, { x: "2.5px" }], {
		duration: 1000,
		fill: "both",
	});
	waapi.pause();
	waapi.currentTime = 0;
	const animated = read();
	rect.style.setProperty("x", "7.5px", "important");
	const important = read();
	rect.style.removeProperty("x");
	waapi.cancel();
	root.setCurrentTime(1);
	const after = read();
	result.push({ before, animated, important, after });
	return result;
})();
