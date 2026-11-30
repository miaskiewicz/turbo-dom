async function focusRemovalCase(name) {
	const caseName = name;
	const noActiveRead = name.endsWith("-no-active-read");
	if (noActiveRead) name = name.slice(0, -15);
	const events = [],
		checkpoints = [],
		refs = new Map();
	const remember = (node, label) => {
		refs.set(node, label);
		return node;
	};
	const label = (node) =>
		node == null ? null : refs.get(node) || node.nodeName || "unknown";
	remember(document, "document");
	remember(document.body, "body");
	const host = remember(document.createElement("div"), "host");
	const left = remember(document.createElement("div"), "left");
	const right = remember(document.createElement("div"), "right");
	const target = remember(
		document.createElement(name.startsWith("interest") ? "button" : "input"),
		"target",
	);
	const other = remember(document.createElement("button"), "other");
	const replacement = remember(document.createElement("button"), "replacement");
	document.body.append(host);
	host.append(left, right, other);
	let root = null;
	if (name.startsWith("shadow")) {
		root = remember(
			left.attachShadow({ mode: name.includes("closed") ? "closed" : "open" }),
			"shadowRoot",
		);
		root.append(target);
	} else left.append(target);
	let interestEvents = 0;
	if (name.startsWith("interest")) {
		const popover = remember(document.createElement("div"), "interestTarget");
		popover.id = "focus-removal-interest-target";
		popover.setAttribute("popover", "manual");
		target.setAttribute("interestfor", popover.id);
		host.append(popover);
		popover.addEventListener("interest", () => {
			interestEvents++;
			checkpoint("inside-interest-before");
			target.remove();
			checkpoint("inside-interest-after");
		});
	}
	let foreign = null;
	if (name.startsWith("adopt") || name.includes("adopt")) {
		const frame = remember(document.createElement("iframe"), "frame");
		host.append(frame);
		foreign = frame.contentDocument;
		if (!foreign || !foreign.body)
			throw Error("Connected about:blank document unavailable");
		remember(foreign, "foreignDocument");
		remember(foreign.body, "foreignBody");
	}
	const state = () => ({
		active: noActiveRead ? "unread" : label(document.activeElement),
		rootActive: noActiveRead
			? "unread"
			: root
				? label(root.activeElement)
				: null,
		foreignActive: noActiveRead
			? "unread"
			: foreign
				? label(foreign.activeElement)
				: null,
		connected: target.isConnected,
		parent: label(target.parentNode),
		owner: label(target.ownerDocument),
		hostConnected: host.isConnected,
	});
	let phase = "setup",
		reentered = false;
	const checkpoint = (at) => checkpoints.push({ at, ...state() });
	const record = (site) => (event) => {
		events.push({
			sequence: events.length,
			phase,
			site,
			type: event.type,
			class: Object.prototype.toString.call(event),
			constructor: event.constructor?.name,
			eventPhase: event.eventPhase,
			target: label(event.target),
			currentTarget: label(event.currentTarget),
			relatedTarget: label(event.relatedTarget),
			bubbles: event.bubbles,
			composed: event.composed,
			cancelable: event.cancelable,
			isTrusted: event.isTrusted,
			path: event.composedPath().map(label),
			...state(),
		});
	};
	for (const node of [
		document,
		host,
		left,
		right,
		target,
		other,
		...(root ? [root] : []),
	]) {
		for (const type of ["focus", "focusin", "blur", "focusout"]) {
			node.addEventListener(type, record(`${label(node)}:capture`), true);
			node.addEventListener(type, record(`${label(node)}:bubble`));
		}
	}
	target.addEventListener("blur", () => {
		if (
			reentered ||
			(!name.startsWith("reentry") &&
				!name.includes("listener") &&
				!name.startsWith("transfer"))
		)
			return;
		reentered = true;
		checkpoint("reentry-before");
		if (name === "reentry-remove-other") other.remove();
		if (name === "adopt-listener-edit")
			target.append(document.createElement("span"));
		if (name === "adopt-listener-rehome") foreign.body.append(target);
		if (name === "append-listener-cycle") target.append(right);
		if (name === "append-listener-rehome") right.append(target);
		if (name === "transfer-reentry-focus-other") {
			host.append(replacement);
			replacement.focus();
		}

		if (name === "reentry-remove-self") target.remove();
		if (name === "reentry-remove-parent") left.remove();
		if (name === "reentry-mutate-descendant")
			target.append(document.createElement("span"));
		if (name === "reentry-focus-other") other.focus();
		if (name === "reentry-adopt") foreign.adoptNode(target);
		if (name === "reentry-adopt-focus") {
			foreign.body.append(target);
			target.focus();
		}
		if (name === "reentry-document-open") {
			document.open();
			document.write("<!doctype html><body>new</body>");
			document.close();
		}

		if (name === "reentry-reinsert") right.append(target);
		if (name === "reentry-refocus") {
			right.append(target);
			target.focus();
		}
		checkpoint("reentry-after");
	});
	let focusTransferred = false;
	target.addEventListener("focus", () => {
		if (
			name === "focus-listener-transfer" &&
			phase === "mutation" &&
			!focusTransferred
		) {
			focusTransferred = true;
			other.focus();
		}
	});
	let poisonedPerformance = null;
	if (name === "poison-focus-internals") {
		poisonedPerformance = Object.getOwnPropertyDescriptor(
			globalThis,
			"performance",
		);
		Object.defineProperty(Event, Symbol.hasInstance, {
			configurable: true,
			get() {
				throw Error("author instanceof reached");
			},
		});
		Object.defineProperty(globalThis, "performance", {
			configurable: true,
			get() {
				throw Error("author performance reached");
			},
		});
	}
	if (name === "poison-focus-globals") {
		globalThis.FocusEvent = function () {
			throw Error("author FocusEvent reached");
		};
		globalThis.Event = function () {
			throw Error("author Event reached");
		};
	}
	target.focus();
	checkpoint("focused");
	phase = "mutation";
	checkpoint("before-mutation");
	let outcome;
	try {
		switch (name) {
			case "noop":
				break;
			case "interest-handler-remove":
				await new Promise((resolve) => setTimeout(resolve, 750));
				break;
			case "click-handler-remove":
				other.addEventListener("click", () => target.remove());
				other.click();
				break;
			case "explicit-blur":
				target.blur();
				break;
			case "focus-transfer":
				other.focus();
				break;
			case "direct-remove":
				target.remove();
				break;
			case "ancestor-remove":
				left.remove();
				break;
			case "remove-child":
				left.removeChild(target);
				break;
			case "replace-child":
				left.replaceChild(replacement, target);
				break;
			case "replace-with":
				target.replaceWith(replacement);
				break;
			case "inner-html":
				left.innerHTML = "<button>new</button>";
				break;
			case "text-content":
				left.textContent = "new";
				break;
			case "replace-children":
				left.replaceChildren(replacement);
				break;
			case "append-move":
				right.append(target);
				break;
			case "insert-before-move":
				right.insertBefore(target, null);
				break;
			case "same-parent-move":
				left.append(target);
				break;
			case "move-before":
				if (typeof right.moveBefore !== "function")
					return { name, unsupported: "moveBefore" };
				right.moveBefore(target, null);
				break;
			case "adopt-only":
				foreign.adoptNode(target);
				break;
			case "adopt-append":
				foreign.body.append(target);
				break;
			case "shadow-open-remove":
			case "shadow-closed-remove":
				left.remove();
				break;
			case "shadow-child-remove":
				target.remove();
				break;
			case "reentry-remove-other":
			case "reentry-reinsert":
			case "reentry-refocus":
			case "reentry-remove-self":
			case "reentry-remove-parent":
			case "reentry-mutate-descendant":
			case "reentry-focus-other":
			case "reentry-adopt":
			case "reentry-adopt-focus":
			case "reentry-document-open":
				target.remove();
				break;
			case "poison-focus-globals":
				target.remove();
				break;
			case "adopt-listener-edit":
			case "adopt-listener-rehome":
				foreign.adoptNode(target);
				break;
			case "append-listener-cycle":
			case "append-listener-rehome":
				right.append(target);
				break;
			case "focus-listener-transfer":
				target.blur();
				target.focus();
				break;
			case "poison-focus-internals":
				target.remove();
				break;
			case "transfer-reentry-focus-other":
				other.focus();
				break;
			case "unfocused-remove":
				other.remove();
				break;
			case "failed-remove":
				right.removeChild(target);
				break;
			case "failed-cycle":
				target.append(host);
				break;
			case "document-open":
				document.open();
				document.write("<!doctype html><body>new</body>");
				document.close();
				break;
			default:
				throw Error(`Unknown case ${name}`);
		}
		outcome = { kind: "return" };
	} catch (error) {
		outcome = { kind: "throw", name: error.name, message: error.message };
	}
	if (poisonedPerformance) {
		Object.defineProperty(globalThis, "performance", poisonedPerformance);
		delete Event[Symbol.hasInstance];
	}
	checkpoint("after-mutation");
	phase = "microtask";
	await Promise.resolve();
	checkpoint("microtask");
	phase = "task";
	await new Promise((resolve) => setTimeout(resolve, 0));
	checkpoint("task");
	phase = "later-transfer";
	other.focus();
	checkpoint("after-later-transfer");
	phase = "later-blur";
	target.blur();
	checkpoint("after-later-blur");
	return {
		name: caseName,
		outcome,
		reentered,
		interestEvents,
		checkpoints,
		events,
		...(name === "adopt-listener-edit"
			? {
					preservedChildren: Array.from(
						target.childNodes,
						(node) => node.nodeName,
					),
				}
			: {}),
	};
}
