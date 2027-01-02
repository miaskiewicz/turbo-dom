import { runProbe } from "./dom-wpt-shared-oracle.mjs";

await runProbe({
	url: "/dom/nodes/Document-cloneNode-about-base-url-relative.window.html",
});
