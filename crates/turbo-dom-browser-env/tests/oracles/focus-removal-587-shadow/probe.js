async function shadowFocusPath(name) {
	const unread = name.endsWith("-no-active-read"),
		kind = unread ? name.slice(0, -15) : name;
	const refs = new Map([
		[document, "document"],
		[document.body, "body"],
		[globalThis, "window"],
	]);
	const remember = (node, label) => {
		refs.set(node, label);
		return node;
	};
	const label = (node) =>
		node == null ? null : refs.get(node) || node.nodeName || "unknown";
	const host = remember(document.createElement("div"), "host");
	document.body.append(host);
	const outer = remember(
		host.attachShadow({ mode: kind === "open" ? "open" : "closed" }),
		"outerRoot",
	);
	let root = outer,
		innerHost = null;
	if (kind.startsWith("nested")) {
		innerHost = remember(document.createElement("div"), "innerHost");
		outer.append(innerHost);
		root = remember(
			innerHost.attachShadow({
				mode: kind === "nested-mixed" ? "open" : "closed",
			}),
			"innerRoot",
		);
	}
	const input = remember(document.createElement("input"), "input");
	let slot = null;
	if (kind.includes("slot")) {
		slot = remember(document.createElement("slot"), "slot");
		root.append(slot);
		(innerHost || host).append(input);
	} else root.append(input);
	const frame = remember(document.createElement("iframe"), "frame");
	document.body.append(frame);
	const foreign = remember(frame.contentDocument, "foreignDocument");
	remember(foreign.body, "foreignBody");
	const state = () => ({
		active: unread ? "unread" : label(document.activeElement),
		outerActive: unread ? "unread" : label(outer.activeElement),
		innerActive: unread
			? "unread"
			: root === outer
				? null
				: label(root.activeElement),
		owner: label(input.ownerDocument),
		parent: label(input.parentNode),
		connected: input.isConnected,
	});
	const events = [],
		checkpoints = [];
	let phase = "setup";
	for (const node of new Set(
		[document, host, outer, innerHost, root, slot, input].filter(Boolean),
	))
		for (const capture of [true, false])
			node.addEventListener(
				"focusout",
				(event) =>
					events.push({
						site: label(node) + ":" + (capture ? "capture" : "bubble"),
						target: label(event.target),
						current: label(event.currentTarget),
						phase: event.eventPhase,
						class: Object.prototype.toString.call(event),
						related: label(event.relatedTarget),
						bubbles: event.bubbles,
						composed: event.composed,
						trusted: event.isTrusted,
						path: event.composedPath().map(label),
						...state(),
					}),
				capture,
			);
	input.addEventListener(
		"focusout",
		() => {
			foreign.body.append(input);
			checkpoints.push({ at: "adopted", ...state() });
		},
		true,
	);
	input.focus();
	checkpoints.push({ at: "focused", ...state() });
	phase = "blur";
	if (kind === "nested-closed-noncomposed")
		input.dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
	else input.blur();
	checkpoints.push({ at: "after", ...state() });
	await Promise.resolve();
	checkpoints.push({ at: "microtask", ...state() });
	return { name, events, checkpoints };
}
