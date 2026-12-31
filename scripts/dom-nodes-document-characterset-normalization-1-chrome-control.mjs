import { runProbe } from "./dom-wpt-shared-oracle.mjs";

await runProbe({
	url: "/dom/nodes/Document-characterSet-normalization-1.html",
});
