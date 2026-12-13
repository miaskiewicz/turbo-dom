(async () => {
	const ns = "http://www.w3.org/2000/svg";
	const o = document.createElementNS(ns, "svg"),
		i = document.createElementNS(ns, "svg"),
		g = document.createElementNS(ns, "g"),
		r = document.createElementNS(ns, "rect");
	o.setAttribute("width", 200);
	o.setAttribute("height", 100);
	o.setAttribute("viewBox", "0 0 100 100");
	i.setAttribute("x", 10);
	i.setAttribute("y", 20);
	i.setAttribute("width", 40);
	i.setAttribute("height", 20);
	i.setAttribute("viewBox", "0 0 20 20");
	g.setAttribute("transform", "translate(5 8)");
	document.body.appendChild(o);
	o.appendChild(g);
	g.appendChild(i);
	i.appendChild(r);
	const values = (e) => {
		const m = e.getCTM();
		return [e.localName, m.a, m.b, m.c, m.d, m.e, m.f];
	};
	const nested = [o, g, i, r].map(values);
	i.removeAttribute("viewBox");
	i.removeAttribute("x");
	i.removeAttribute("y");
	o.removeAttribute("viewBox");
	r.setAttribute("transform", "scale(2 3)");
	const attr = values(r);
	r.style.transform = "matrix(1,0,0,1,7,9)";
	const css = values(r);
	r.style.transform = "none";
	const none = values(r);
	r.style.transform = "scale(2)";
	r.style.transformOrigin = "10px 20px";
	const origin = values(r);
	o.remove();
	return JSON.stringify({ nested, attr, css, none, origin });
})();
