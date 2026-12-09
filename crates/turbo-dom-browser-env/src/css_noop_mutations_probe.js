(async () => {
	const element = document.createElement("textarea");
	document.body.append(element);
	const observer = new MutationObserver(() => {});
	observer.observe(element, { attributes: true, attributeOldValue: true });
	const rows = [];
	const step = (name, action) => {
		action();
		rows.push([
			name,
			element.getAttribute("style"),
			observer.takeRecords().map((record) => record.oldValue),
		]);
	};
	step("invalid absent height", () => {
		element.style.height = "NaNpx";
	});
	step("remove absent overflow", () => {
		element.style.overflow = "";
	});
	step("first width", () => {
		element.style.width = "100%";
	});
	step("same width", () => {
		element.style.width = "100%";
	});
	step("canonical width", () => {
		element.style.width = "010px";
	});
	step("same canonical width", () => {
		element.style.width = "10px";
	});
	step("priority change", () => {
		element.style.setProperty("width", "10px", "important");
	});
	step("same priority", () => {
		element.style.setProperty("width", "10px", "important");
	});
	step("clear priority", () => {
		element.style.width = "10px";
	});
	step("margin", () => {
		element.style.margin = "1px";
	});
	step("same longhand after shorthand", () => {
		element.style.marginTop = "1px";
	});

	step("same margin expansion", () => {
		element.style.margin = "1px 1px";
	});
	step("partial margin change", () => {
		element.style.marginLeft = "2px";
	});
	step("same shorthand after longhand", () => {
		element.style.margin = "1px 1px 1px 2px";
	});

	step("restore margin", () => {
		element.style.margin = "1px";
	});
	step("custom", () => {
		element.style.setProperty("--x", "one");
	});
	step("same custom", () => {
		element.style.setProperty("--x", "one");
	});
	step("pending shorthand", () => {
		element.style.margin = "var(--x)";
	});
	step("same pending shorthand", () => {
		element.style.margin = "var(--x)";
	});
	step("changed pending shorthand", () => {
		element.style.margin = "var(--y)";
	});
	step("pending to concrete", () => {
		element.style.margin = "2px";
	});
	step("pending border", () => {
		element.style.border = "var(--x)";
	});
	step("pending border subset", () => {
		element.style.borderWidth = "var(--x)";
	});

	step("same cssText", () => {
		element.style.cssText = element.style.cssText;
	});
	step("same setAttribute", () => {
		element.setAttribute("style", element.getAttribute("style"));
	});
	step("precise width", () => {
		element.style.width = "1.0000001px";
	});
	step("different float same text", () => {
		element.style.width = "1px";
	});
	step("same rounded float", () => {
		element.style.width = "1.00000001px";
	});
	step("same rounded float again", () => {
		element.style.width = "1.00000002px";
	});

	observer.disconnect();
	element.remove();
	const loop = document.createElement("textarea");
	document.body.append(loop);
	let deliveries = 0;
	const repeated = new MutationObserver(() => {
		if (++deliveries < 8) {
			loop.style.width = "100%";
			loop.style.height = "NaNpx";
			loop.style.overflow = "";
		}
	});
	repeated.observe(loop, { attributes: true });
	loop.style.width = "100%";
	for (let index = 0; index < 12; index++) await Promise.resolve();
	repeated.disconnect();
	loop.remove();
	return JSON.stringify({ rows, deliveries });
})();
