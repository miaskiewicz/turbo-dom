// Extract only the reviewed inline script from the pinned HTML variant.
export function codecSource(file, source) {
	if (!file.endsWith(".html")) return source;
	const inline = [];
	for (const [, attrs, body] of source.matchAll(
		/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi,
	)) {
		const path = /\bsrc=["']([^"']+)["']/.exec(attrs)?.[1];
		if (
			path &&
			![
				"/resources/testharness.js",
				"/resources/testharnessreport.js",
			].includes(path)
		)
			throw Error("Unreviewed WPT script");
		if (!path) inline.push(body);
	}
	if (!inline.length) throw Error("Missing WPT body");
	return inline.join("\n");
}
