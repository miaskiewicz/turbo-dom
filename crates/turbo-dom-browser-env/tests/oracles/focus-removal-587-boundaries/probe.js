async function focusBoundaryCase(name) {
	const unread = name.endsWith("-no-active-read");
	const kind = unread ? name.slice(0, -15) : name;
	const frame = document.createElement("iframe");
	document.body.append(frame);
	const child = frame.contentDocument;
	const input = (
		kind === "adopt-focus-event-realm" ? document : child
	).createElement("input");
	child.body.append(input);
	const other = document.createElement("button"),
		destination = (kind.startsWith("same-") ? child : document).createElement(
			"div",
		);
	document.body.append(other);
	(kind.startsWith("same-") ? child : document).body.append(destination);
	const reference = destination.ownerDocument.createElement("span");
	destination.append(reference);
	const sourceOther = child.createElement("div");
	child.body.append(sourceOther);
	const inert = document.implementation.createHTMLDocument("inert");
	const refs = new Map([
		[document, "outer"],
		[document.body, "body"],
		[frame, "frame"],
		[child, "child"],
		[child.body, "childBody"],
		[input, "input"],
		[other, "other"],
		[destination, "destination"],
		[reference, "reference"],
		[sourceOther, "sourceOther"],
		[inert, "inert"],
		[inert.body, "inertBody"],
	]);
	const label = (value) =>
		value == null ? null : refs.get(value) || value.nodeName || "window";
	const state = () => ({
		active: unread ? "unread" : label(document.activeElement),
		childActive: unread ? "unread" : label(child.activeElement),
		inputParent: label(input.parentNode),
		inputOwner: label(input.ownerDocument),
		inputConnected: input.isConnected,
		frameOwner: label(frame.ownerDocument),
		frameConnected: frame.isConnected,
		destinationOwner: label(destination.ownerDocument),
		destinationConnected: destination.isConnected,
		referenceParent: label(reference.parentNode),
		referenceOwner: label(reference.ownerDocument),
	});
	const outerFocusPrototype = FocusEvent.prototype,
		childFocusPrototype = frame.contentWindow.FocusEvent.prototype;
	const events = [],
		checkpoints = [];
	let phase = "setup";
	for (const node of [document, child, input, other])
		for (const type of ["focus", "blur", "focusin", "focusout", "click"])
			node.addEventListener(
				type,
				(event) =>
					events.push({
						type: event.type,
						target: label(event.target),
						current: label(event.currentTarget),
						related: label(event.relatedTarget),
						class: Object.prototype.toString.call(event),
						prototype:
							Object.getPrototypeOf(event) === outerFocusPrototype
								? "outer"
								: Object.getPrototypeOf(event) === childFocusPrototype
									? "child"
									: "other",
						phase,
						...state(),
					}),
				true,
			);
	input.focus();
	checkpoints.push({ at: "initial", ...state() });
	phase = "mutation";
	let outcome;
	try {
		if (kind === "foreign-append-source-rehome") {
			input.addEventListener("blur", () => {
				sourceOther.append(input);
			});
			destination.append(input);
		} else if (
			kind.includes("reference") ||
			kind === "same-replace-old-adopt"
		) {
			input.addEventListener("blur", () => {
				if (kind.endsWith("remove")) reference.remove();
				else inert.body.append(reference);
			});
			if (kind === "same-replace-old-adopt")
				destination.replaceChild(input, reference);
			else destination.insertBefore(input, reference);
		} else if (kind === "foreign-append-adopt-destination") {
			input.addEventListener("blur", () => {
				child.body.append(destination);
			});
			destination.append(input);
		} else if (kind === "adopt-focus-event-realm") {
			input.blur();
			input.focus();
		} else if (kind === "outer-click-nested-focus") {
			input.addEventListener("blur", () => {
				destination.append(input);
			});
			other.addEventListener("click", () => input.remove());
			other.click();
		} else if (kind === "frame-active-remove") {
			frame.remove();
		} else {
			other.focus();
			other.addEventListener("blur", () => {
				if (kind === "frame-focus-remove") frame.remove();
				else if (kind === "frame-focus-adopt") inert.body.append(frame);
				else throw Error("Unknown case");
			});
			input.focus();
		}
		outcome = { kind: "return" };
	} catch (error) {
		outcome = { kind: "throw", name: error.name, message: error.message };
	}
	checkpoints.push({ at: "after", ...state() });
	await Promise.resolve();
	checkpoints.push({ at: "microtask", ...state() });
	return { name, outcome, events, checkpoints };
}
