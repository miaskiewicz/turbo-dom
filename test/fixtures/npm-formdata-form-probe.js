function probe(window) {
	const d = window.document,
		out = {};
	function run(name, html, fn) {
		d.body.innerHTML = html;
		try {
			out[name] = fn(d.querySelector("form"));
		} catch (e) {
			out[name] = { error: e.name };
		}
	}
	run(
		"external",
		'<form id="f"><input name="in" value="i"></form><input form="f" name="out" value="o"><button form="f" name="b" value="yes">B</button>',
		(f) => [...new window.FormData(f, d.querySelector("button"))],
	);
	run(
		"reassociated",
		'<form id="f"><input name="in" value="i" form="g"><button form="g" name="b" value="yes">B</button></form><form id="g"></form>',
		(f) => [...new window.FormData(f, d.querySelector("button"))],
	);
	run("image", '<form><input type="image"></form>', (f) => [
		...new window.FormData(f, f.firstElementChild),
	]);
	run(
		"charset",
		'<form><input type="hidden" name="_charset_" value="wrong"><textarea name="t" dirname="direction">hi</textarea></form>',
		(f) => [...new window.FormData(f)],
	);
	run("event", '<form><input name="x" value="1"></form>', (f) => {
		let e;
		f.addEventListener("formdata", (x) => (e = x));
		new window.FormData(f);
		return {
			isTrusted: e.isTrusted,
			bubbles: e.bubbles,
			cancelable: e.cancelable,
			constructor: e.constructor.name,
			formDataOwn: Object.hasOwn(e, "formData"),
		};
	});
	run("reentry", '<form><input name="x" value="1"></form>', (f) => {
		let count = 0,
			result;
		f.addEventListener("formdata", () => {
			if (++count === 1) {
				try {
					new window.FormData(f);
					result = "accepted";
				} catch (e) {
					result = e.name;
				}
			}
		});
		new window.FormData(f);
		return { count, result };
	});
	run(
		"fieldset",
		'<form><fieldset disabled><legend><input name="yes" value="1"></legend><input name="no" value="2"></fieldset><fieldset disabled><legend>one</legend><legend><input name="no2" value="3"></legend></fieldset></form>',
		(f) => [...new window.FormData(f)],
	);
	run("namedImage", '<form><input type="image" name="map"></form>', (f) => [
		...new window.FormData(f, f.firstElementChild),
	]);
	run(
		"directional",
		'<form dir="rtl"><input name="a" dirname="ad" value="x"><textarea name="t" dirname="td" dir="ltr">v</textarea><input type="hidden" name="h" dirname="no" value="z"><input type="checkbox" name="c" dirname="no" checked></form>',
		(f) => [...new window.FormData(f)],
	);
	run("foreignControl", '<form><input name="a" value="x"></form>', (f) => {
		const foreign = d.createElementNS("urn:other", "input");
		foreign.setAttribute("name", "foreign");
		foreign.setAttribute("value", "no");
		f.append(foreign);
		return [...new window.FormData(f)];
	});
	run("eventConstructor", "<form></form>", (f) => {
		const data = new window.FormData(),
			event = new window.FormDataEvent("x", { formData: data });
		return {
			isTrusted: event.isTrusted,
			ownsData: Object.hasOwn(event, "formData"),
			data: event.formData === data,
			tag: Object.prototype.toString.call(event),
			length: window.FormDataEvent.length,
		};
	});
	run("dirnameTypes", '<form dir="rtl"></form>', (f) => {
		for (const type of [
			"hidden",
			"text",
			"search",
			"tel",
			"url",
			"email",
			"password",
			"date",
			"month",
			"week",
			"time",
			"datetime-local",
			"number",
			"range",
			"color",
			"checkbox",
			"radio",
			"file",
			"submit",
			"image",
			"reset",
			"button",
		]) {
			const input = d.createElement("input");
			input.type = type;
			input.name = type;
			input.setAttribute("dirname", `d_${type}`);
			f.append(input);
		}
		return [...new window.FormData(f)].filter(([name]) =>
			name.startsWith("d_"),
		);
	});
	run(
		"dirnameSubmit",
		'<form dir="rtl"><input type="submit" name="s" dirname="sd"><input type="submit" dirname="empty"><input name="" dirname="emptytext"><input dirname="namelesstext"><input type="password" name="p" dirname="pd"><input type="submit" name="disabled" dirname="off" disabled></form>',
		(f) => ({
			plain: [...new window.FormData(f)],
			selected: [...new window.FormData(f, f.firstElementChild)],
		}),
	);
	run(
		"emptySubmit",
		'<form><input type="submit" name="s" value="" dirname="sd"><button name="b">Go</button></form>',
		(f) => ({
			input: [...new window.FormData(f, f.firstElementChild)],
			button: [...new window.FormData(f, f.lastElementChild)],
		}),
	);
	run("invalidForm", "<form></form>", (f) =>
		["div", "foreign"].map((kind) => {
			try {
				new window.FormData(
					kind === "div"
						? d.createElement("div")
						: d.createElementNS("urn:other", "form"),
				);
				return null;
			} catch (e) {
				return [e.name, e instanceof TypeError];
			}
		}),
	);
	run("constructorArgs", "<form></form>", (f) => ({
		length: window.FormData.length,
		args: [
			{},
			"x",
			d.createElement("div"),
			null,
			undefined,
			d.createElementNS("urn:other", "div"),
		].map((submitter) => {
			try {
				return ["ok", [...new window.FormData(undefined, submitter)]];
			} catch (e) {
				return [e.name, e instanceof TypeError];
			}
		}),
	}));
	run("appendOverride", '<form><input name="x" value="one"></form>', (f) => {
		const append = window.FormData.prototype.append;
		window.FormData.prototype.append = () => {
			throw Error("append called");
		};
		try {
			class Data extends window.FormData {
				append() {
					throw Error("subclass append called");
				}
			}
			return { base: [...new window.FormData(f)], subclass: [...new Data(f)] };
		} finally {
			window.FormData.prototype.append = append;
		}
	});
	return out;
}
