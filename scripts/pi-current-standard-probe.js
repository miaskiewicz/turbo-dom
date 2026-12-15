(() => {
	const rows = [];
	for (const [kind, doc] of [
		["html", document],
		["xml", new DOMParser().parseFromString("<root/>", "application/xml")],
	]) {
		const pi = doc.createProcessingInstruction("x", 'a="x\ty\nz\r"');
		const parsed = pi.getAttribute("a");
		pi.setAttribute("a", '\t\n\r &<>"');
		const serialized = pi.data;
		pi.setAttribute("$draft-name", "\0");
		pi.toggleAttribute("0draft-name", true);
		rows.push({
			kind,
			parsed,
			serialized,
			draftName: pi.getAttribute("$draft-name"),
			draftToggle: pi.hasAttribute("0draft-name"),
		});
	}
	const el = document.createElement("div");
	el.innerHTML = '<?x a=">"?>';
	return { rows, htmlTerminator: el.firstChild.data };
})();
