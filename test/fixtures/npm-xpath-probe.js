(function (w) {
	const d = w.document.implementation.createHTMLDocument("");
	d.body.innerHTML =
		'<section id="scope"><p data-key="one">alpha</p><p data-key="two">beta<b>nested</b></p></section><p>outside</p>';
	const scope = d.getElementById("scope"),
		resultRows = (r) => {
			const out = [];
			for (let i = 0; i < r.snapshotLength; i++) {
				const n = r.snapshotItem(i);
				out.push([n.nodeType, n.nodeName, n.textContent]);
			}
			return out;
		};
	const paths = [
		"/html/body/section/p",
		"p",
		"P",
		"p[2]",
		"p/@data-key",
		"p[1] | p[2]/b",
		"p[2]/preceding-sibling::p",
		"p[1]/following::p",
		"p[2]/b/preceding::p",
	];
	const pathRows = paths.map((source) => [
		source,
		resultRows(d.evaluate(source, scope, null, 7)),
	]);
	const scalars = [
		d.evaluate("count(p)", scope, null, 1).numberValue,
		d.evaluate("string(p[2])", scope, null, 2).stringValue,
		d.evaluate("boolean(p[@data-key='two'])", scope, null, 3).booleanValue,
	];
	const nullable = [
		d.evaluate("//non-span", scope, null, 9).singleNodeValue === null,
		d.evaluate("//b", scope, null, 9).singleNodeValue ===
			scope.querySelector("b"),
	];
	const attr = d.evaluate("p/@data-key", scope, null, 9).singleNodeValue,
		attributes = [
			attr === scope.firstChild.getAttributeNode("data-key"),
			attr.ownerElement === scope.firstChild,
			attr.ownerDocument === d,
			d.evaluate("string(.)", attr, null, 2).stringValue,
			d.evaluate("parent::*", attr, null, 9).singleNodeValue ===
				scope.firstChild,
			d.evaluate("self::*", attr, null, 9).singleNodeValue === null,
		];
	const inferred = ["1", "'x'", "true()", "p"].map(
		(source) => d.evaluate(source, scope).resultType,
	);
	const expression = d.createExpression("p[1]"),
		compiled = [
			expression instanceof w.XPathExpression,
			expression.evaluate(scope, 9).singleNodeValue === scope.firstChild,
		];
	const evaluator = new w.XPathEvaluator(),
		evaluated = [
			evaluator.evaluate("count(p)", scope, null, 1).numberValue,
			evaluator.createNSResolver(scope) === scope,
			evaluator.createExpression("true()").evaluate(scope).booleanValue,
		];
	const iterator = d.evaluate("p", scope, null, 5),
		snapshot = d.evaluate("p", scope, null, 7),
		first = scope.firstChild;
	iterator.iterateNext();
	first.setAttribute("data-key", "changed");
	let mutationError;
	try {
		iterator.iterateNext();
	} catch (e) {
		mutationError = e.name;
	}
	first.remove();
	const mutation = [
		iterator.invalidIteratorState,
		mutationError,
		snapshot.snapshotLength,
		snapshot.snapshotItem(0) === first,
		snapshot.snapshotItem(2) === null,
		snapshot.invalidIteratorState,
	];
	const upper = d.createElementNS("urn:Case", "x:Upper"),
		lower = d.createElementNS("urn:Case", "x:upper");
	d.body.append(upper, lower);
	upper.setAttributeNS("urn:Attr", "a:Key", "value");
	const prefixes = [];
	const ns = d.createExpression("x:Upper/@a:Key", (p) => {
		prefixes.push(p);
		return p === "x" ? "urn:Case" : "urn:Attr";
	});
	const namespaces = [
		prefixes,
		ns.evaluate(d.body, 9).singleNodeValue ===
			upper.getAttributeNodeNS("urn:Attr", "Key"),
		d.evaluate("x:upper", d.body, () => "urn:Case", 9).singleNodeValue ===
			lower,
		d.evaluate("Upper", d.body, null, 7).snapshotLength,
	];
	const host = d.createElement("div"),
		root = host.attachShadow({ mode: "closed" });
	root.innerHTML = '<span id="inside">shadow</span>';
	const inside = root.firstChild;
	const shadow = [
		d.evaluate("/*", inside, null, 9).singleNodeValue === inside,
		d.evaluate("id('inside')", inside, null, 9).singleNodeValue === inside,
		d.evaluate("id('scope')", inside, null, 9).singleNodeValue === null,
	];
	const errors = [];
	for (const run of [
		() => d.evaluate("p[", scope),
		() => d.evaluate("p", scope, null, 42),
		() => d.evaluate("count(p)", scope, null, 7),
		() => d.createExpression("x:p"),
		() => d.createExpression("$x"),
		() => d.createExpression("unknown()"),
		() => expression.evaluate(d.createDocumentFragment()),
		() => snapshot.numberValue,
		() => new w.XPathResult(),
	]) {
		try {
			run();
			errors.push(null);
		} catch (e) {
			errors.push(e.name);
		}
	}
	return {
		pathRows,
		scalars,
		nullable,
		attributes,
		inferred,
		compiled,
		evaluated,
		mutation,
		namespaces,
		shadow,
		errors,
	};
});
