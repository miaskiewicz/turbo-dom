((win) => {
	const source = new win.DOMParser().parseFromString(
		'<html xmlns="http://www.w3.org/1999/xhtml"><head><base href="https://example.test/first/"/></head><body/></html>',
		"application/xhtml+xml",
	);
	const clone = source.cloneNode(true),
		base = clone.querySelector("base"),
		rows = [];
	const row = (label) => rows.push([label, clone.baseURI]);
	row("initial");
	for (const [label, value] of [
		["empty", ""],
		["whitespace", " \t\n\r\f "],
		["second", "https://example.test/second/"],
		["invalid", "http://["],
		["data", "data:text/plain,base"],
		["javascript", "javascript:void(0)"],
	]) {
		base.setAttribute("href", value);
		row(label);
	}
	base.removeAttribute("href");
	row("absent");
	const other = clone.createElementNS("http://www.w3.org/1999/xhtml", "base");
	other.setAttribute("href", "");
	clone.documentElement.append(other);
	row("new-empty");
	other.remove();
	row("removed-empty");
	base.setAttribute("href", "https://example.test/third/");
	row("third");
	base.remove();
	row("removed-base");
	return { url: source.URL, rows };
})(globalThis);
