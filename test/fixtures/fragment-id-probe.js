(function (document) {
	const lookup = document.defaultView.DocumentFragment.prototype.getElementById;
	const fragment = document.createDocumentFragment();
	const error = (fn) => {
		try {
			fn();
			return null;
		} catch (e) {
			return e.name;
		}
	};
	const node = (id, tag = "span") => {
		const element = document.createElement(tag);
		element.id = id;
		return element;
	};
	const errors = [null, undefined, {}, document, document.documentElement].map(
		(receiver) => error(() => lookup.call(receiver, "x")),
	);
	errors.push(
		error(() => lookup.call(fragment)),
		error(() => lookup.call(fragment, Symbol("x"))),
	);
	let brandCalls = 0;
	errors.push(
		error(() =>
			lookup.call(
				{},
				{
					toString() {
						brandCalls++;
						return "x";
					},
				},
			),
		),
	);
	const first = node("x"),
		parent = node("parent", "div"),
		nested = node("x"),
		last = node("x");
	parent.append(nested);
	fragment.append(first, parent, last);
	const order = [lookup.call(fragment, "x") === first];
	first.remove();
	order.push(lookup.call(fragment, "x") === nested);
	parent.remove();
	order.push(lookup.call(fragment, "x") === last);
	const inserted = node("x");
	let conversions = 0;
	order.push(
		lookup.call(fragment, {
			toString() {
				conversions++;
				fragment.prepend(inserted);
				return "x";
			},
		}) === inserted,
	);
	const nullNode = node("null"),
		undefinedNode = node("undefined");
	fragment.append(nullNode, undefinedNode);
	const converted = [
		lookup.call(fragment, null) === nullNode,
		lookup.call(fragment, undefined) === undefinedNode,
		conversions,
		brandCalls,
	];
	fragment.replaceChildren();
	const namespaced = document.createElement("span");
	namespaced.setAttributeNS("urn:test", "n:id", "ns");
	fragment.append(namespaced, node(""));
	const absent = [
		lookup.call(fragment, "ns"),
		lookup.call(fragment, ""),
		lookup.call(fragment, "absent"),
	];
	const host = node("host", "div"),
		shadow = host.attachShadow({ mode: "closed" }),
		shadowChild = node("shadow");
	shadow.append(shadowChild);
	fragment.append(host);
	const template = document.createElement("template");
	template.content.append(node("template"));
	fragment.append(template);
	const boundaries = [
		lookup.call(fragment, "shadow") === null,
		lookup.call(fragment, "template") === null,
		lookup.call(shadow, "shadow") === shadowChild,
	];
	return { errors, order, converted, absent, boundaries };
});
