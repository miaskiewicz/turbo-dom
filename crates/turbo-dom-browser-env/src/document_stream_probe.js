(() => {
	const out = {};
	const attempt = (fn) => {
		try {
			return { value: fn() };
		} catch (error) {
			return { error: error.name, message: error.message };
		}
	};
	const snapshot = (doc) => [
		doc.readyState,
		doc.compatMode,
		doc.documentElement?.outerHTML ?? null,
		doc.defaultView === null,
	];
	function run(doc, label) {
		const row = (out[label] = {});
		row.methods = ["open", "write", "writeln", "close"].map((name) => {
			const f = doc[name],
				d = Object.getOwnPropertyDescriptor(Document.prototype, name);
			return [
				name,
				typeof f,
				f?.name,
				f?.length,
				f === document[name],
				!!d,
				d?.enumerable,
				d?.writable,
				d?.configurable,
			];
		});
		row.before = snapshot(doc);
		const oldBody = doc.body,
			oldChild = doc.createElement("b"),
			detached = doc.createElement("aside");
		oldBody.append(oldChild);
		let documentEvents = 0,
			windowEvents = 0,
			oldEvents = 0,
			detachedEvents = 0;
		doc.addEventListener("streamtest", () => documentEvents++);
		oldChild.addEventListener("streamtest", () => oldEvents++);
		detached.addEventListener("streamtest", () => detachedEvents++);
		doc.defaultView?.addEventListener("streamtest", () => windowEvents++);
		row.open = attempt(() => doc.open() === doc);
		row.afterOpen = snapshot(doc);
		const lifecycle = [];
		for (const type of ["readystatechange", "DOMContentLoaded", "load"])
			doc.addEventListener(type, () => lifecycle.push([type, doc.readyState]));
		doc.defaultView?.addEventListener("load", () =>
			lifecycle.push(["window.load", doc.readyState]),
		);
		row.old = [
			oldBody.ownerDocument === doc,
			oldBody.isConnected,
			oldChild.parentNode === oldBody,
		];
		doc.dispatchEvent(new Event("streamtest"));
		oldChild.dispatchEvent(new Event("streamtest"));
		detached.dispatchEvent(new Event("streamtest"));
		doc.defaultView?.dispatchEvent(new Event("streamtest"));
		row.listeners = [documentEvents, windowEvents, oldEvents, detachedEvents];
		row.firstReturn = attempt(
			() =>
				doc.write(
					'<!doctype html><html><head><title>A</title></head><body><main id="a">one',
				) === undefined,
		);
		row.first = snapshot(doc);
		const a = doc.getElementById("a"),
			text = a?.firstChild;
		doc.write('<span id="b">two</span>');
		row.second = [
			snapshot(doc),
			doc.getElementById("a") === a,
			doc.getElementById("b")?.parentNode === a,
			a?.firstChild === text,
		];
		doc.write('</main><p id="sp');
		doc.write('lit">ok</p>');
		row.split = [
			doc.getElementById("split")?.textContent,
			doc.getElementById("a") === a,
		];
		doc.writeln("tail");
		row.close = attempt(() => doc.close() === undefined);
		row.final = snapshot(doc);
		row.lifecycle = lifecycle.slice();
		row.writeAfterClose = attempt(() => {
			doc.write('<p id="new">new</p>');
			return [snapshot(doc), doc.getElementById("a") === null];
		});
		doc.close();
	}
	run(document.implementation.createHTMLDocument("old"), "created");
	const frame = document.createElement("iframe");
	document.body.append(frame);
	run(frame.contentDocument, "iframe");
	frame.remove();
	const other = document.implementation.createHTMLDocument("");
	out.convert = attempt(() => {
		let count = 0;
		other.open();
		other.write(
			{
				toString() {
					count++;
					return "<p>A</p>";
				},
			},
			null,
			undefined,
		);
		other.close();
		return [count, other.body.textContent];
	});
	out.symbol = attempt(() => other.write(Symbol("x")));
	out.receiver = attempt(() => Document.prototype.open.call({}));
	out.xml = attempt(() =>
		document.implementation.createDocument(null, "root").open(),
	);
	out.scripts = {};
	for (const kind of ["created", "iframe"]) {
		const frame = kind === "iframe" ? document.createElement("iframe") : null;
		if (frame) document.body.append(frame);
		const doc = frame
			? frame.contentDocument
			: document.implementation.createHTMLDocument("");
		out.scripts[kind] = attempt(() => {
			doc.open();
			doc.write(
				'<script>document.documentElement.dataset.ran="yes"</script><body>ok',
			);
			return [doc.documentElement?.dataset.ran ?? null, doc.readyState];
		});
		doc.close();
		frame?.remove();
	}
	const live = document.createElement("iframe");
	document.body.append(live);
	const ld = live.contentDocument;
	out.nested = attempt(() => {
		ld.open();
		ld.write(
			'<body><p id="before">B</p><script>document.write("<b id=nested>N</b>"); globalThis.streamSeen = document.getElementById("after") !== null;</script><p id="after">A</p>',
		);
		return [ld.body.innerHTML, live.contentWindow.streamSeen];
	});
	ld.close();
	live.remove();
	const units = document.implementation.createHTMLDocument("");
	units.open();
	units.write('<p id="u">', String.fromCharCode(0xd83d));
	units.write(String.fromCharCode(0xde00), String.fromCharCode(0xd800), "\r");
	units.write("\nX</p>");
	units.close();
	out.units = Array.from(
		{ length: units.getElementById("u").textContent.length },
		(_, i) => units.getElementById("u").textContent.charCodeAt(i),
	);
	const sf = document.createElement("iframe");
	document.body.append(sf);
	const sd = sf.contentDocument,
		sw = sf.contentWindow;
	const retained = [];
	let shadowEvents = 0;
	for (const mode of ["open", "closed"]) {
		const host = sd.createElement("div");
		sd.body.append(host);
		const root = host.attachShadow({ mode });
		const button = sd.createElement("button");
		root.append(button);
		button.addEventListener("click", () => shadowEvents++);
		button.setAttribute("onclick", "globalThis.streamInlineHit=1");
		retained.push(button);
	}
	sd.open();
	for (const button of retained) button.dispatchEvent(new sw.Event("click"));
	out.shadow = [
		shadowEvents,
		retained.map((button) => button.onclick === null),
		retained.map((button) => button.ownerDocument === sd),
		typeof sw.streamInlineHit,
	];
	sd.close();
	sf.remove();
	const ranges = document.implementation.createHTMLDocument("");
	ranges.open();
	ranges.write("<!doctype html><body><table id=t>");
	const bodyRange = ranges.createRange();
	bodyRange.setStart(ranges.body, 1);
	bodyRange.collapse(true);
	ranges.write("foster<tr><td>x</td></tr></table><p id=range>abc");
	const text = ranges.getElementById("range").firstChild,
		textRange = ranges.createRange();
	textRange.setStart(text, 1);
	textRange.setEnd(text, 2);
	ranges.write("def</p>");
	ranges.close();
	out.ranges = [
		bodyRange.startContainer === ranges.body,
		bodyRange.startOffset,
		textRange.startContainer === text,
		textRange.startOffset,
		textRange.endOffset,
		textRange.toString(),
		ranges.body.innerHTML,
	];
	try {
		const moves = document.implementation.createHTMLDocument("");
		moves.open();
		moves.write("<body><b id=format><p id=moved>one");
		const moved = moves.getElementById("moved"),
			mr = moves.createRange();
		mr.setStart(moved.firstChild, 1);
		mr.setEnd(moved.firstChild, 2);
		const parentRange = moves.createRange();
		parentRange.setStart(moves.getElementById("format"), 1);
		parentRange.collapse(true);
		moves.write("</b>two");
		out.reparent = [
			mr.startContainer.nodeName,
			mr.startContainer.id || null,
			mr.startOffset,
			mr.endContainer.nodeName,
			mr.endOffset,
			mr.toString(),
			moved === moves.getElementById("moved"),
			moves.body.innerHTML,
			parentRange.startContainer.nodeName,
			parentRange.startOffset,
		];
		const oldContainer = parentRange.startContainer;
		const insertedOld = moves.createElement("hr");
		oldContainer.append(insertedOld);
		out.rangeOldContainer = [parentRange.startOffset, parentRange.endOffset];
		insertedOld.remove();
		out.rangeOldContainer.push(parentRange.startOffset, parentRange.endOffset);

		const copied = parentRange.cloneRange();
		parentRange.collapse(true);
		const sibling = moves.createElement("hr");
		moves.body.insertBefore(sibling, moved);
		const rangeLife = [
			[
				parentRange.startOffset,
				parentRange.endOffset,
				copied.startOffset,
				copied.endOffset,
			],
		];
		sibling.remove();
		rangeLife.push([
			parentRange.startOffset,
			parentRange.endOffset,
			copied.startOffset,
			copied.endOffset,
		]);
		moves.write("later");
		moves.close();
		rangeLife.push([
			parentRange.startOffset,
			parentRange.endOffset,
			copied.startOffset,
			copied.endOffset,
		]);
		const destination = document.implementation.createHTMLDocument("");
		destination.body.append(destination.adoptNode(moved));
		rangeLife.push([parentRange.startOffset, copied.startOffset]);
		destination.body.prepend(destination.createElement("hr"));
		rangeLife.push([parentRange.startOffset, copied.startOffset]);
		let setterError;
		try {
			parentRange.setStart(parentRange.startContainer, 999);
		} catch (error) {
			setterError = error.name;
		}
		rangeLife.push([
			setterError,
			parentRange.startOffset,
			parentRange.endOffset,
		]);
		parentRange.setStart(parentRange.startContainer, 0);
		moves.body.prepend(moves.createElement("hr"));
		rangeLife.push([
			parentRange.startOffset,
			parentRange.endOffset,
			copied.startOffset,
		]);
		parentRange.collapse(false);
		moves.body.prepend(moves.createElement("hr"));
		rangeLife.push([parentRange.startOffset, parentRange.endOffset]);
		out.rangeLifecycle = rangeLife;
	} catch (error) {
		out.rangeLifecycleError = { error: error.name, message: error.message };
	}
	const boundary = document.implementation.createHTMLDocument("");
	boundary.open();
	boundary.write("<body><p>a</p>");
	const edges = [0, 1].map((offset) => {
		const r = boundary.createRange();
		r.setStart(boundary.body, offset);
		r.collapse(true);
		return r;
	});
	boundary.write("<p>b</p>");
	out.appendBoundaries = edges.map((r) => r.startOffset);
	boundary.close();
	const setter_sf = document.createElement("iframe");
	document.body.append(setter_sf);
	const setter_sd = setter_sf.contentDocument;
	setter_sd.open();
	setter_sd.write("<body><p>a</p><p>b</p><p>c</p>");
	const setter_sr = setter_sd.createRange();
	setter_sr.setStart(setter_sd.body, 1);
	setter_sr.setEnd(setter_sd.body, 3);
	const setter_selected = setter_sf.contentWindow.getSelection();
	setter_selected.removeAllRanges();
	setter_selected.addRange(setter_sr);
	setter_sd.write("<p>d</p>");
	setter_sr.setStart(setter_sd.body, {
		valueOf() {
			setter_sd.body.prepend(setter_sd.createElement("hr"));
			return 1;
		},
	});
	out.selectedRangeSetter = [
		setter_sr.startOffset,
		setter_sr.endOffset,
		setter_selected.anchorOffset,
		setter_selected.focusOffset,
	];
	setter_sd.close();

	const pi = document.implementation.createHTMLDocument("");
	pi.open();
	pi.write("<?tar");
	pi.write("get data?><p>x");
	pi.close();
	out.instructions = [
		pi.firstChild.nodeType,
		pi.firstChild.nodeName,
		pi.firstChild.nodeValue,
	];
	try {
		const animationFrame = document.createElement("iframe");
		animationFrame.width = "300";
		document.body.append(animationFrame);
		const animationDoc = animationFrame.contentDocument;
		animationDoc.head.innerHTML =
			"<style>@keyframes narrow{from{opacity:.5}to{opacity:1}}@keyframes wide{from{opacity:.1}to{opacity:1}}@media(max-width:400px){#effect{animation:narrow 1s linear both paused}}@media(min-width:401px){#effect{animation:wide 1s linear both paused}}</style>";
		animationDoc.body.innerHTML = "<div id=effect></div>";
		const animationTarget = animationDoc.getElementById("effect");
		const borrowed = Document.prototype.getAnimations.call(animationDoc);
		const own = animationTarget.getAnimations();
		out.frameAnimations = [
			borrowed.length,
			own.length,
			borrowed[0]?.effect.target === animationTarget,
			own[0]?.effect.target === animationTarget,
			own[0]?.animationName,
		];
		animationFrame.width = "600";
		out.frameAnimations.push(animationTarget.getAnimations()[0]?.animationName);
		out.animationReceiver = attempt(() =>
			Document.prototype.getAnimations.call({}),
		);
	} catch (error) {
		out.frameAnimationsError = { error: error.name, message: error.message };
	}
	const openDoc = document.implementation.createHTMLDocument("");
	openDoc.body.textContent = "keep";
	const conversions = [];
	const opened = attempt(() =>
		openDoc.open(
			{
				toString() {
					conversions.push("first");
					return "text/html";
				},
			},
			{
				toString() {
					conversions.push("second");
					throw new Error("open conversion");
				},
			},
		),
	);
	out.openArguments = [
		conversions,
		opened.error || null,
		openDoc.body?.textContent ?? null,
	];
	const symbolOpen = attempt(() => openDoc.open(Symbol("type")));
	out.openArguments.push(symbolOpen.error || null);

	return out;
})();
