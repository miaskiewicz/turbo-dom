# XPath provider provenance

`xpath.cjs` and `xpath.LICENSE` are byte-identical copies of the repository's existing
native provider files in `crates/turbo-dom-browser-env/src/xpath_provider/`.
The provider is MIT-licensed `xpath@0.0.35` from <https://github.com/goto100/xpath>.
Source SHA-256: `4ee74ef09301a2c5c5ce194367286fda65b65e589150456d5a9d19bc6b517224`.
No npm dependency is downloaded at runtime. The npm bridge evaluates this fixed,
trusted provider inside a private Node VM context. Page XPath input is parsed as
XPath, never as JavaScript. The provider's automatic installation on a global
document is disabled by the wrapper's local `document = undefined`.
