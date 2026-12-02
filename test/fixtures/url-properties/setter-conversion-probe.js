(() => {
	document.head.innerHTML = "";
	document.body.innerHTML = "";
	const a = document.createElement("a");
	document.body.append(a);
	const out = { errors: [], missing: [], invalid: [], changed: [] };
	for (const raw of [null, "http://[", "https://old.example/start"]) {
		for (const property of [
			"protocol",
			"username",
			"password",
			"host",
			"hostname",
			"port",
			"pathname",
			"search",
			"hash",
		]) {
			if (raw === null) a.removeAttribute("href");
			else a.setAttribute("href", raw);
			try {
				a[property] = Symbol("value");
				out.errors.push("missing error");
			} catch (error) {
				out.errors.push(error.name);
			}
		}
	}
	a.removeAttribute("href");
	let calls = 0;
	a.pathname = {
		toString() {
			calls++;
			a.href = "https://created.example/start";
			return "/created";
		},
	};
	out.missing = [calls, a.href];
	calls = 0;
	a.href = "http://[";
	a.hash = {
		toString() {
			calls++;
			a.href = "https://repaired.example/";
			return "#repaired";
		},
	};
	out.invalid = [calls, a.href];
	calls = 0;
	a.href = "https://old.example/start";
	a.pathname = {
		toString() {
			calls++;
			a.href = "https://new.example/start";
			return "/changed";
		},
	};
	out.changed.push([calls, a.href]);
	const base = document.createElement("base");
	base.href = "/old/";
	document.head.append(base);
	calls = 0;
	a.href = "relative";
	a.hash = {
		toString() {
			calls++;
			base.href = "https://base.example/new/";
			return "#changed";
		},
	};
	out.changed.push([calls, a.href]);
	const other = document.implementation.createHTMLDocument("");
	const otherBase = other.createElement("base");
	otherBase.href = "https://adopted.example/";
	other.head.append(otherBase);
	calls = 0;
	a.href = "relative";
	a.search = {
		toString() {
			calls++;
			other.body.append(other.adoptNode(a));
			return "?adopted";
		},
	};
	out.adopted = [calls, a.href];
	const sentinel = {};
	try {
		a.hash = {
			toString() {
				throw sentinel;
			},
		};
	} catch (error) {
		out.sameException = error === sentinel;
	}
	return out;
})();
