(() =>
	["cancelable", "composed"].map((key) => {
		const d = document.implementation.createHTMLDocument("");
		d.open();
		d.write("<p>ready");
		let calls = 0,
			error = null;
		Object.defineProperty(Object.prototype, key, {
			configurable: true,
			get() {
				calls++;
				throw Error("inherited event option");
			},
		});
		try {
			d.close();
		} catch (e) {
			error = e.message;
		} finally {
			delete Object.prototype[key];
		}
		return [calls, error, d.readyState, d.body.textContent];
	}))();
