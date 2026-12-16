import{createHash}from'node:crypto';
export const NEXT50_RESOURCE_FRAME_SOURCES=Object.freeze({
"dom/nodes/Node-isEqualNode-xhtml.xhtml":"17c7e5e5fdd03ee093b05f05aecf69773d32e05ab1ef0f8b5be7f5332e28e8bb",
  "dom/nodes/Node-parentNode.html": "b75ea6854d1202d8c187f9b78ccb227dee25c3c65e3f4edefa84bc63b6b04956",
  "dom/nodes/Document-createElement.html": "bc29eb43b538602cd7a1ad86fb3b9f12f81ebabf6dc9d4590374e3d06e493e67",
  "dom/nodes/Document-createElementNS.html": "dd33dabb7f49766f816015e7972593a2788b5210b03bf0d87f6b84865aef6ce5",
  "dom/nodes/Document-createElement-namespace.html": "c2037330b704b3479b09345545a05f7e58a3280945eb9b5513eec5e87cb4df04",
  "dom/nodes/ParentNode-querySelector-All.html": "6c357bec5c25f26250866ca6592e781527f76331302102ecced05e4a4a468d53",
  "dom/nodes/Element-matches.html": "68cbaa9dfedd52cce051af5a7c5db668cc6d16e12992b25fcf5dfa2b2ccd4497",
  "dom/nodes/Element-webkitMatchesSelector.html": "5b250eea365390f67a0778a8b11ed7c902c38f4af1ea2d0fd87f14ee18783f6d"
});
export const NEXT50_RESOURCE_FRAME_HELPERS=Object.freeze({
"dom/nodes/Node-isEqualNode-iframe1.xml":"c760a75b7fcb1a10c04c3135eb12f809d1de665f98a705ec143414c88a101699","dom/nodes/Node-isEqualNode-iframe2.xml":"3afb42f1e746b01616a186dd5b51def1f5b3221655b78e9db2ffacc1575cd791",
  "resources/testharness.js": "7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa",
  "resources/testharnessreport.js": "3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae",
  "dom/nodes/Node-parentNode-iframe.html": "f9154eb551f07193ada78cb021ebd4ede3f9ea3af5f1502ed3c7b54d4c37de58",
  "common/dummy.xml": "11c8c8db88f191408a50edec6eb103a76f11804d4806407fc3bcfbfcde0b75e0",
  "common/dummy.xhtml": "b57b4bf4e92b8faaf5a49906776ad43b31c64c38a89e3e3b23155ba7173dd6c8",
  "dom/nodes/Document-createElementNS.js": "afe9bf9bc08be2a708b029c3b943375e6306a915616bfb97b9d79838f0ac9b80",
  "dom/nodes/Document-createElement-namespace-tests/bare_mathml.html": "b6a2b1dfcead71632fc19b6aeedab8614b95e5bb4c7e1eff5333d17104cedbc8",
  "dom/nodes/Document-createElement-namespace-tests/bare_mathml.svg": "b6a2b1dfcead71632fc19b6aeedab8614b95e5bb4c7e1eff5333d17104cedbc8",
  "dom/nodes/Document-createElement-namespace-tests/bare_mathml.xhtml": "b6a2b1dfcead71632fc19b6aeedab8614b95e5bb4c7e1eff5333d17104cedbc8",
  "dom/nodes/Document-createElement-namespace-tests/bare_mathml.xml": "b6a2b1dfcead71632fc19b6aeedab8614b95e5bb4c7e1eff5333d17104cedbc8",
  "dom/nodes/Document-createElement-namespace-tests/bare_svg.html": "b12e0d83ce2357d80b89c57694814d0a3abdaf8c40724f2049af8b7f01b7812b",
  "dom/nodes/Document-createElement-namespace-tests/bare_svg.svg": "b12e0d83ce2357d80b89c57694814d0a3abdaf8c40724f2049af8b7f01b7812b",
  "dom/nodes/Document-createElement-namespace-tests/bare_svg.xhtml": "b12e0d83ce2357d80b89c57694814d0a3abdaf8c40724f2049af8b7f01b7812b",
  "dom/nodes/Document-createElement-namespace-tests/bare_svg.xml": "b12e0d83ce2357d80b89c57694814d0a3abdaf8c40724f2049af8b7f01b7812b",
  "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.html": "b633a587c652d02386c4f16f8c6f6aab7352d97f16367c3c40576214372dd628",
  "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.svg": "b633a587c652d02386c4f16f8c6f6aab7352d97f16367c3c40576214372dd628",
  "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.xhtml": "b633a587c652d02386c4f16f8c6f6aab7352d97f16367c3c40576214372dd628",
  "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.xml": "b633a587c652d02386c4f16f8c6f6aab7352d97f16367c3c40576214372dd628",
  "dom/nodes/Document-createElement-namespace-tests/empty.html": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  "dom/nodes/Document-createElement-namespace-tests/empty.svg": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  "dom/nodes/Document-createElement-namespace-tests/empty.xhtml": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  "dom/nodes/Document-createElement-namespace-tests/empty.xml": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  "dom/nodes/Document-createElement-namespace-tests/mathml.html": "b76fda5ff276abf4dcf7c215c8a1810dfb50022fc9fdff473dc3b31931220278",
  "dom/nodes/Document-createElement-namespace-tests/mathml.svg": "b76fda5ff276abf4dcf7c215c8a1810dfb50022fc9fdff473dc3b31931220278",
  "dom/nodes/Document-createElement-namespace-tests/mathml.xhtml": "b76fda5ff276abf4dcf7c215c8a1810dfb50022fc9fdff473dc3b31931220278",
  "dom/nodes/Document-createElement-namespace-tests/mathml.xml": "b76fda5ff276abf4dcf7c215c8a1810dfb50022fc9fdff473dc3b31931220278",
  "dom/nodes/Document-createElement-namespace-tests/minimal_html.html": "1ddeb53eae76115496b248a8cdd8a10eaa4dfdc61422effb7d8199ac788ef7c1",
  "dom/nodes/Document-createElement-namespace-tests/minimal_html.svg": "1ddeb53eae76115496b248a8cdd8a10eaa4dfdc61422effb7d8199ac788ef7c1",
  "dom/nodes/Document-createElement-namespace-tests/minimal_html.xhtml": "1ddeb53eae76115496b248a8cdd8a10eaa4dfdc61422effb7d8199ac788ef7c1",
  "dom/nodes/Document-createElement-namespace-tests/minimal_html.xml": "1ddeb53eae76115496b248a8cdd8a10eaa4dfdc61422effb7d8199ac788ef7c1",
  "dom/nodes/Document-createElement-namespace-tests/svg.html": "8d9b4b794affc5daf4eafa12e0c6294ab31aaeed330886145676bd6b832e8b98",
  "dom/nodes/Document-createElement-namespace-tests/svg.svg": "8d9b4b794affc5daf4eafa12e0c6294ab31aaeed330886145676bd6b832e8b98",
  "dom/nodes/Document-createElement-namespace-tests/svg.xhtml": "8d9b4b794affc5daf4eafa12e0c6294ab31aaeed330886145676bd6b832e8b98",
  "dom/nodes/Document-createElement-namespace-tests/svg.xml": "8d9b4b794affc5daf4eafa12e0c6294ab31aaeed330886145676bd6b832e8b98",
  "dom/nodes/Document-createElement-namespace-tests/xhtml.html": "99af9dacec3549256efe233625fc1f9fbb028aeb1e47fa7f109c18ce91eb5b32",
  "dom/nodes/Document-createElement-namespace-tests/xhtml.svg": "99af9dacec3549256efe233625fc1f9fbb028aeb1e47fa7f109c18ce91eb5b32",
  "dom/nodes/Document-createElement-namespace-tests/xhtml.xhtml": "99af9dacec3549256efe233625fc1f9fbb028aeb1e47fa7f109c18ce91eb5b32",
  "dom/nodes/Document-createElement-namespace-tests/xhtml.xml": "99af9dacec3549256efe233625fc1f9fbb028aeb1e47fa7f109c18ce91eb5b32",
  "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.html": "978fd97a51fcd12d91f2aaac2dcd1f7f557a3b6becfa503a6c3b878635807038",
  "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.svg": "978fd97a51fcd12d91f2aaac2dcd1f7f557a3b6becfa503a6c3b878635807038",
  "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.xhtml": "978fd97a51fcd12d91f2aaac2dcd1f7f557a3b6becfa503a6c3b878635807038",
  "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.xml": "978fd97a51fcd12d91f2aaac2dcd1f7f557a3b6becfa503a6c3b878635807038",
  "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.html": "14a1ddddf447bf176c24078ed32298610140914c0b8d409cde329e68fa7894c5",
  "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.svg": "14a1ddddf447bf176c24078ed32298610140914c0b8d409cde329e68fa7894c5",
  "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.xhtml": "14a1ddddf447bf176c24078ed32298610140914c0b8d409cde329e68fa7894c5",
  "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.xml": "14a1ddddf447bf176c24078ed32298610140914c0b8d409cde329e68fa7894c5",
  "dom/nodes/selectors.js": "cffc3f46deb933d63d4cb2cfd811d3ec21ec7804faab4826c8aba1868459e8d1",
  "dom/nodes/ParentNode-querySelector-All.js": "39fc48041ffc3fc998664251da1d56e8920f203688916b9b3cf9718fc62a4afe",
  "dom/nodes/ParentNode-querySelector-All-content.html": "40eff9f6df0986178d2e138c256369fd22f09a8d15ba03fd1bef2ac2c104f9e2",
  "dom/nodes/Element-matches.js": "e557f2f3f061a3da5e8bf865f4cfc5edfe0069b30e3f0df4a7c3e495496b1adf",
  "dom/nodes/Element-matches-init.js": "c7541713f43eb67ad85d2fd1f7e14faf666569407f3d330d339d75ee14f3bfc0"
});
export const NEXT50_RESOURCE_FRAME_CLOSURES=Object.freeze({
"dom/nodes/Node-isEqualNode-xhtml.xhtml":["resources/testharness.js", "resources/testharnessreport.js", "dom/nodes/Node-isEqualNode-iframe1.xml", "dom/nodes/Node-isEqualNode-iframe2.xml"],
  "dom/nodes/Node-parentNode.html": [
    "resources/testharness.js",
    "resources/testharnessreport.js",
    "dom/nodes/Node-parentNode-iframe.html"
  ],
  "dom/nodes/Document-createElement.html": [
    "resources/testharness.js",
    "resources/testharnessreport.js",
    "common/dummy.xml",
    "common/dummy.xhtml"
  ],
  "dom/nodes/Document-createElementNS.html": [
    "resources/testharness.js",
    "resources/testharnessreport.js",
    "dom/nodes/Document-createElementNS.js",
    "common/dummy.xml",
    "common/dummy.xhtml"
  ],
  "dom/nodes/Document-createElement-namespace.html": [
    "resources/testharness.js",
    "resources/testharnessreport.js",
    "dom/nodes/Document-createElement-namespace-tests/bare_mathml.html",
    "dom/nodes/Document-createElement-namespace-tests/bare_mathml.svg",
    "dom/nodes/Document-createElement-namespace-tests/bare_mathml.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/bare_mathml.xml",
    "dom/nodes/Document-createElement-namespace-tests/bare_svg.html",
    "dom/nodes/Document-createElement-namespace-tests/bare_svg.svg",
    "dom/nodes/Document-createElement-namespace-tests/bare_svg.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/bare_svg.xml",
    "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.html",
    "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.svg",
    "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.xml",
    "dom/nodes/Document-createElement-namespace-tests/empty.html",
    "dom/nodes/Document-createElement-namespace-tests/empty.svg",
    "dom/nodes/Document-createElement-namespace-tests/empty.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/empty.xml",
    "dom/nodes/Document-createElement-namespace-tests/mathml.html",
    "dom/nodes/Document-createElement-namespace-tests/mathml.svg",
    "dom/nodes/Document-createElement-namespace-tests/mathml.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/mathml.xml",
    "dom/nodes/Document-createElement-namespace-tests/minimal_html.html",
    "dom/nodes/Document-createElement-namespace-tests/minimal_html.svg",
    "dom/nodes/Document-createElement-namespace-tests/minimal_html.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/minimal_html.xml",
    "dom/nodes/Document-createElement-namespace-tests/svg.html",
    "dom/nodes/Document-createElement-namespace-tests/svg.svg",
    "dom/nodes/Document-createElement-namespace-tests/svg.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/svg.xml",
    "dom/nodes/Document-createElement-namespace-tests/xhtml.html",
    "dom/nodes/Document-createElement-namespace-tests/xhtml.svg",
    "dom/nodes/Document-createElement-namespace-tests/xhtml.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/xhtml.xml",
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.html",
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.svg",
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.xml",
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.html",
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.svg",
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.xhtml",
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.xml"
  ],
  "dom/nodes/ParentNode-querySelector-All.html": [
    "resources/testharness.js",
    "resources/testharnessreport.js",
    "dom/nodes/selectors.js",
    "dom/nodes/ParentNode-querySelector-All.js",
    "dom/nodes/ParentNode-querySelector-All-content.html"
  ],
  "dom/nodes/Element-matches.html": [
    "resources/testharness.js",
    "resources/testharnessreport.js",
    "dom/nodes/selectors.js",
    "dom/nodes/ParentNode-querySelector-All.js",
    "dom/nodes/Element-matches.js",
    "dom/nodes/Element-matches-init.js",
    "dom/nodes/ParentNode-querySelector-All-content.html"
  ],
  "dom/nodes/Element-webkitMatchesSelector.html": [
    "resources/testharness.js",
    "resources/testharnessreport.js",
    "dom/nodes/selectors.js",
    "dom/nodes/ParentNode-querySelector-All.js",
    "dom/nodes/Element-matches.js",
    "dom/nodes/Element-matches-init.js",
    "dom/nodes/ParentNode-querySelector-All-content.html"
  ]
});
export const NEXT50_FRAME_NAVIGATIONS=Object.freeze({
"dom/nodes/Node-isEqualNode-xhtml.xhtml":{"dom/nodes/Node-isEqualNode-iframe1.xml": {"sha256": "c760a75b7fcb1a10c04c3135eb12f809d1de665f98a705ec143414c88a101699", "mimeType": "application/xml"}, "dom/nodes/Node-isEqualNode-iframe2.xml": {"sha256": "3afb42f1e746b01616a186dd5b51def1f5b3221655b78e9db2ffacc1575cd791", "mimeType": "application/xml"}},
  "dom/nodes/Node-parentNode.html": {
    "dom/nodes/Node-parentNode-iframe.html": {
      "sha256": "f9154eb551f07193ada78cb021ebd4ede3f9ea3af5f1502ed3c7b54d4c37de58",
      "mimeType": "text/html"
    }
  },
  "dom/nodes/Document-createElement.html": {
    "common/dummy.xml": {
      "sha256": "11c8c8db88f191408a50edec6eb103a76f11804d4806407fc3bcfbfcde0b75e0",
      "mimeType": "application/xml"
    },
    "common/dummy.xhtml": {
      "sha256": "b57b4bf4e92b8faaf5a49906776ad43b31c64c38a89e3e3b23155ba7173dd6c8",
      "mimeType": "application/xhtml+xml"
    }
  },
  "dom/nodes/Document-createElementNS.html": {
    "common/dummy.xml": {
      "sha256": "11c8c8db88f191408a50edec6eb103a76f11804d4806407fc3bcfbfcde0b75e0",
      "mimeType": "application/xml"
    },
    "common/dummy.xhtml": {
      "sha256": "b57b4bf4e92b8faaf5a49906776ad43b31c64c38a89e3e3b23155ba7173dd6c8",
      "mimeType": "application/xhtml+xml"
    }
  },
  "dom/nodes/Document-createElement-namespace.html": {
    "dom/nodes/Document-createElement-namespace-tests/bare_mathml.html": {
      "sha256": "b6a2b1dfcead71632fc19b6aeedab8614b95e5bb4c7e1eff5333d17104cedbc8",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_mathml.svg": {
      "sha256": "b6a2b1dfcead71632fc19b6aeedab8614b95e5bb4c7e1eff5333d17104cedbc8",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_mathml.xhtml": {
      "sha256": "b6a2b1dfcead71632fc19b6aeedab8614b95e5bb4c7e1eff5333d17104cedbc8",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_mathml.xml": {
      "sha256": "b6a2b1dfcead71632fc19b6aeedab8614b95e5bb4c7e1eff5333d17104cedbc8",
      "mimeType": "application/xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_svg.html": {
      "sha256": "b12e0d83ce2357d80b89c57694814d0a3abdaf8c40724f2049af8b7f01b7812b",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_svg.svg": {
      "sha256": "b12e0d83ce2357d80b89c57694814d0a3abdaf8c40724f2049af8b7f01b7812b",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_svg.xhtml": {
      "sha256": "b12e0d83ce2357d80b89c57694814d0a3abdaf8c40724f2049af8b7f01b7812b",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_svg.xml": {
      "sha256": "b12e0d83ce2357d80b89c57694814d0a3abdaf8c40724f2049af8b7f01b7812b",
      "mimeType": "application/xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.html": {
      "sha256": "b633a587c652d02386c4f16f8c6f6aab7352d97f16367c3c40576214372dd628",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.svg": {
      "sha256": "b633a587c652d02386c4f16f8c6f6aab7352d97f16367c3c40576214372dd628",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.xhtml": {
      "sha256": "b633a587c652d02386c4f16f8c6f6aab7352d97f16367c3c40576214372dd628",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/bare_xhtml.xml": {
      "sha256": "b633a587c652d02386c4f16f8c6f6aab7352d97f16367c3c40576214372dd628",
      "mimeType": "application/xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/empty.html": {
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/empty.svg": {
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/empty.xhtml": {
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/empty.xml": {
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "mimeType": "application/xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/mathml.html": {
      "sha256": "b76fda5ff276abf4dcf7c215c8a1810dfb50022fc9fdff473dc3b31931220278",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/mathml.svg": {
      "sha256": "b76fda5ff276abf4dcf7c215c8a1810dfb50022fc9fdff473dc3b31931220278",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/mathml.xhtml": {
      "sha256": "b76fda5ff276abf4dcf7c215c8a1810dfb50022fc9fdff473dc3b31931220278",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/mathml.xml": {
      "sha256": "b76fda5ff276abf4dcf7c215c8a1810dfb50022fc9fdff473dc3b31931220278",
      "mimeType": "application/xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/minimal_html.html": {
      "sha256": "1ddeb53eae76115496b248a8cdd8a10eaa4dfdc61422effb7d8199ac788ef7c1",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/minimal_html.svg": {
      "sha256": "1ddeb53eae76115496b248a8cdd8a10eaa4dfdc61422effb7d8199ac788ef7c1",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/minimal_html.xhtml": {
      "sha256": "1ddeb53eae76115496b248a8cdd8a10eaa4dfdc61422effb7d8199ac788ef7c1",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/minimal_html.xml": {
      "sha256": "1ddeb53eae76115496b248a8cdd8a10eaa4dfdc61422effb7d8199ac788ef7c1",
      "mimeType": "application/xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/svg.html": {
      "sha256": "8d9b4b794affc5daf4eafa12e0c6294ab31aaeed330886145676bd6b832e8b98",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/svg.svg": {
      "sha256": "8d9b4b794affc5daf4eafa12e0c6294ab31aaeed330886145676bd6b832e8b98",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/svg.xhtml": {
      "sha256": "8d9b4b794affc5daf4eafa12e0c6294ab31aaeed330886145676bd6b832e8b98",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/svg.xml": {
      "sha256": "8d9b4b794affc5daf4eafa12e0c6294ab31aaeed330886145676bd6b832e8b98",
      "mimeType": "application/xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml.html": {
      "sha256": "99af9dacec3549256efe233625fc1f9fbb028aeb1e47fa7f109c18ce91eb5b32",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml.svg": {
      "sha256": "99af9dacec3549256efe233625fc1f9fbb028aeb1e47fa7f109c18ce91eb5b32",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml.xhtml": {
      "sha256": "99af9dacec3549256efe233625fc1f9fbb028aeb1e47fa7f109c18ce91eb5b32",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml.xml": {
      "sha256": "99af9dacec3549256efe233625fc1f9fbb028aeb1e47fa7f109c18ce91eb5b32",
      "mimeType": "application/xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.html": {
      "sha256": "978fd97a51fcd12d91f2aaac2dcd1f7f557a3b6becfa503a6c3b878635807038",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.svg": {
      "sha256": "978fd97a51fcd12d91f2aaac2dcd1f7f557a3b6becfa503a6c3b878635807038",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.xhtml": {
      "sha256": "978fd97a51fcd12d91f2aaac2dcd1f7f557a3b6becfa503a6c3b878635807038",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_changed.xml": {
      "sha256": "978fd97a51fcd12d91f2aaac2dcd1f7f557a3b6becfa503a6c3b878635807038",
      "mimeType": "application/xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.html": {
      "sha256": "14a1ddddf447bf176c24078ed32298610140914c0b8d409cde329e68fa7894c5",
      "mimeType": "text/html"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.svg": {
      "sha256": "14a1ddddf447bf176c24078ed32298610140914c0b8d409cde329e68fa7894c5",
      "mimeType": "image/svg+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.xhtml": {
      "sha256": "14a1ddddf447bf176c24078ed32298610140914c0b8d409cde329e68fa7894c5",
      "mimeType": "application/xhtml+xml"
    },
    "dom/nodes/Document-createElement-namespace-tests/xhtml_ns_removed.xml": {
      "sha256": "14a1ddddf447bf176c24078ed32298610140914c0b8d409cde329e68fa7894c5",
      "mimeType": "application/xml"
    }
  },
  "dom/nodes/ParentNode-querySelector-All.html": {
    "dom/nodes/ParentNode-querySelector-All-content.html": {
      "sha256": "40eff9f6df0986178d2e138c256369fd22f09a8d15ba03fd1bef2ac2c104f9e2",
      "mimeType": "text/html"
    }
  },
  "dom/nodes/Element-matches.html": {
    "dom/nodes/ParentNode-querySelector-All-content.html": {
      "sha256": "40eff9f6df0986178d2e138c256369fd22f09a8d15ba03fd1bef2ac2c104f9e2",
      "mimeType": "text/html"
    }
  },
  "dom/nodes/Element-webkitMatchesSelector.html": {
    "dom/nodes/ParentNode-querySelector-All-content.html": {
      "sha256": "40eff9f6df0986178d2e138c256369fd22f09a8d15ba03fd1bef2ac2c104f9e2",
      "mimeType": "text/html"
    }
  }
});
export function isNext50ResourceFrame(file,url,bytes){return url==='/'+file&&Boolean(NEXT50_RESOURCE_FRAME_SOURCES[file])&&createHash('sha256').update(bytes).digest('hex')===NEXT50_RESOURCE_FRAME_SOURCES[file];}
export function isNext50ResourceFrameHelper(file,url,source,name,bytes){return isNext50ResourceFrame(file,url,source)&&NEXT50_RESOURCE_FRAME_CLOSURES[file].includes(name)&&createHash('sha256').update(bytes).digest('hex')===NEXT50_RESOURCE_FRAME_HELPERS[name];}
export function validNext50ResourceFrameResources(file,resources){if(!NEXT50_RESOURCE_FRAME_SOURCES[file])return false;const expected={[file]:NEXT50_RESOURCE_FRAME_SOURCES[file],...Object.fromEntries(NEXT50_RESOURCE_FRAME_CLOSURES[file].map(name=>[name,NEXT50_RESOURCE_FRAME_HELPERS[name]]))};return JSON.stringify(Object.entries(resources).sort())===JSON.stringify(Object.entries(expected).sort());}
