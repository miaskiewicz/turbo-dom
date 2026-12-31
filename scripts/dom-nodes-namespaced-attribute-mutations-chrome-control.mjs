import { runProbe } from "./dom-wpt-shared-oracle.mjs";

await runProbe({ url: "/dom/nodes/namespaced-attribute-mutations.html" });
