(() => {
	const out = {};
	document.head.innerHTML = "";
	document.body.innerHTML =
		"<a id=a href=edit></a><img id=i src=photo.png><form id=f action=save></form>";
	const a = document.getElementById("a"),
		i = document.getElementById("i"),
		f = document.getElementById("f");
	const snapshot = () => [
		a.href,
		i.src,
		f.action,
		document.baseURI,
		document.URL,
		a.baseURI,
	];
	out.initial = snapshot();
	const first = document.createElement("base"),
		second = document.createElement("base");
	first.href = "/assets/";
	second.href = "https://other.example/";
	document.head.append(first, second);
	out.base = [...snapshot(), first.href];
	first.href = "../changed/";
	out.changed = snapshot();
	first.href = "http://[";
	out.invalidBase = snapshot();
	first.href = "javascript:alert(1)";
	out.scriptBase = snapshot();
	first.href = "data:text/plain,x";
	out.dataBase = snapshot();
	first.remove();
	out.removed = snapshot();
	second.remove();
	out.raw = [];
	for (const value of [
		null,
		"",
		"http://[",
		"https://other.example:443/a b?q=x#h",
		"mailto:a@example.com",
		"#fragment",
		"?q=2",
	]) {
		for (const [el, attr] of [
			[a, "href"],
			[i, "src"],
			[f, "action"],
		]) {
			if (value === null) el.removeAttribute(attr);
			else el.setAttribute(attr, value);
		}
		out.raw.push([
			a.href,
			a.protocol,
			a.pathname,
			a.origin,
			a.search,
			i.src,
			f.action,
		]);
	}
	out.components = [];
	const names = [
		"protocol",
		"username",
		"password",
		"host",
		"hostname",
		"port",
		"pathname",
		"search",
		"hash",
	];
	const values = [
		"http:",
		"user",
		"pass",
		"other.example:81",
		"new.example",
		"82",
		"/next path",
		"?x=a b",
		"#new hash",
	];
	a.href = "https://example.com/start";
	for (let n = 0; n < names.length; n++) {
		a[names[n]] = values[n];
		out.components.push([
			names[n],
			a[names[n]],
			a.href,
			a.getAttribute("href"),
		]);
	}
	a.href = "http://[";
	a.pathname = "/ignored";
	out.invalidSetter = [a.href, a.pathname];
	a.removeAttribute("href");
	a.hash = "#ignored";
	out.missingSetter = [a.href, a.protocol];
	a.href = "https://example.com/";
	a.port = "bad";
	out.rejectedSetter = a.href;
	a.href = null;
	i.src = null;
	f.action = null;
	out.nullSetters = [
		a.getAttribute("href"),
		i.getAttribute("src"),
		f.getAttribute("action"),
	];
	return out;
})();
