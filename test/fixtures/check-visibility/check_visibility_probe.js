(() => {
	const doc = document;
	doc.body.innerHTML = `<div id="shown">Shown</div><div id="hidden" style="display:none">Hidden</div>
    <div id="zero" style="width:0;height:0"></div><div id="contents" style="display:contents"><span id="contentsChild">child</span></div>
    <div id="opacity" style="opacity:0"><span id="opacityChild">child</span></div>
    <div id="visibility" style="visibility:hidden"><span id="visibilityChild" style="visibility:visible">child</span></div>
    <div id="cv" style="content-visibility:hidden"><span id="cvChild">child</span></div>
    <div hidden id="hiddenAttr">hidden</div><div hidden="until-found" id="untilFound"><span id="untilChild">hidden</span></div><div hidden id="hiddenOverride" style="display:block">shown</div>
    <input type="hidden" id="hiddenInput"><template id="template">x</template><details id="details"><summary id="summary">summary</summary><span id="detailsChild">child</span></details>
    <svg id="svg"><defs id="defs"><rect id="defsRect" width="2" height="2"/></defs><rect id="rect" width="0" height="0"/></svg>`;
	const options = [
		undefined,
		{ opacityProperty: true },
		{ checkOpacity: true },
		{ visibilityProperty: true },
		{ checkVisibilityCSS: true },
		{ contentVisibilityAuto: true },
	];
	const result = {};
	for (const el of doc.querySelectorAll("[id]"))
		result[el.id] = options.map((option) => el.checkVisibility(option));
	for (const name of [
		"area",
		"datalist",
		"param",
		"rp",
		"noembed",
		"noframes",
		"basefont",
		"audio",
		"dialog",
		"slot",
		"embed",
	]) {
		const element = doc.createElement(name);
		doc.body.append(element);
		result["tag:" + name] = options.map((option) =>
			element.checkVisibility(option),
		);
		element.style.display = "block";
		result["override:" + name] = element.checkVisibility();
	}
	const hiddenEmbed = doc.createElement("embed");
	hiddenEmbed.hidden = true;
	doc.body.append(hiddenEmbed);
	result.hiddenEmbed = hiddenEmbed.checkVisibility();
	const hiddenInput = doc.createElement("input");
	hiddenInput.type = "hidden";
	hiddenInput.style.display = "block";
	doc.body.append(hiddenInput);
	result.hiddenInputOverride = hiddenInput.checkVisibility();
	const popover = doc.createElement("div");
	popover.setAttribute("popover", "");
	doc.body.append(popover);
	result.closedPopover = popover.checkVisibility();
	const detached = doc.createElement("div");
	result.detached = detached.checkVisibility();
	result.inert = doc.implementation
		.createHTMLDocument("")
		.body.checkVisibility();
	const host = doc.createElement("div");
	doc.body.append(host);
	const root = host.attachShadow({ mode: "closed" });
	root.innerHTML = '<div style="display:none"><slot></slot></div>';
	const slotted = doc.createElement("span");
	host.append(slotted);
	result.slottedHidden = slotted.checkVisibility();
	root.innerHTML = "<slot></slot>";
	result.slottedShown = slotted.checkVisibility();
	root.innerHTML = "<span>shadow</span>";
	result.unassigned = slotted.checkVisibility();
	root.innerHTML = '<slot><span id="fallback">fallback</span></slot>';
	result.suppressedFallback = root.getElementById("fallback").checkVisibility();
	host.remove();
	result.conversion = [];
	const conversion = new Proxy(
		{},
		{
			get(_target, key) {
				result.conversion.push(key);
				return false;
			},
		},
	);
	doc.getElementById("hidden").checkVisibility(conversion);
	result.primitives = [null, undefined, 0, false, "x", Symbol("x")].map(
		(value) => {
			try {
				return doc.body.checkVisibility(value);
			} catch (error) {
				return { name: error.name, message: error.message };
			}
		},
	);
	result.brand = [];
	try {
		Element.prototype.checkVisibility.call({}, conversion);
	} catch (error) {
		result.brand.push(error.name);
	}
	return result;
})();
