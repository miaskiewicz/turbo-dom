((win) => {
	const d = win.document,
		rows = [],
		names = ["xmlEncoding", "xmlStandalone", "xmlVersion"];
	for (const doc of [d, d.implementation.createDocument(null, "root")])
		rows.push({
			legacy: names.map((name) => [
				name,
				name in doc,
				Object.prototype.hasOwnProperty.call(win.Document.prototype, name),
				doc[name] ?? null,
			]),
		});
	const input = d.createElement("input");
	input.setAttribute("type", "TeXt");
	input.setAttribute("data-v", "MiXeD");
	const root = d.createElement("div");
	root.append(input);
	for (const selector of [
		'[data-v="MiXeD"]',
		'[data-v="mixed"]',
		'[data-v="mixed" i]',
		'[data-v="MiXeD" s]',
		'[data-v="mixed" s]',
		'[data-v="MiXeD" S]',
		'[type="TEXT"]',
		'[type="TeXt" s]',
		'[type="TEXT" s]',
		':is([data-v="MiXeD" s])',
		':not([data-v="mixed" s])',
		'[data-v="MiXeD" s i]',
	]) {
		try {
			rows.push([
				selector,
				input.matches(selector),
				root.querySelectorAll(selector).length,
				input.closest(selector) === input,
			]);
		} catch (e) {
			rows.push([selector, e.name]);
		}
	}
	return rows;
})(globalThis);
