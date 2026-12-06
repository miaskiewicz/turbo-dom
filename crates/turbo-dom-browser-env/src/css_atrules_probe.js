(() => {
  // CSS at-rule interfaces (gap/cssom-atrules): CSSKeyframesRule (+ CSSKeyframeRule),
  // CSSFontFaceRule, CSSPageRule, CSSCounterStyleRule, CSSPropertyRule, CSSNamespaceRule and
  // CSSMarginRule — their constructor, prototype chain, rule type, cssText, own attributes,
  // the CSSKeyframesRule child list and its appendRule / deleteRule / findRule methods.
  const style = document.createElement("style");
  style.textContent =
    "@namespace svg url(http://www.w3.org/2000/svg);" +
    "@namespace url(http://example.com/default);" +
    "@font-face{font-family:myface;src:url(t.woff2) format(\"woff2\");font-weight:700}" +
    "@keyframes spin{from{opacity:0}50%,60%{opacity:0.5;transform:none}to{opacity:1}}" +
    "@page{margin:1cm}" +
    "@page chapter:first{margin-top:2cm;@top-center{content:\"hi\";color:red}}" +
    '@counter-style thumbs{system:cyclic;symbols:"a";suffix:" "}' +
    '@property --x{syntax:"<color>";inherits:false;initial-value:red}';
  document.head.append(style);
  const sheet = style.sheet;
  const tryRun = (fn) => {
    try {
      return ["ok", fn()];
    } catch (error) {
      return [error.name];
    }
  };
  const chain = (rule) => {
    const names = [];
    for (
      let proto = Object.getPrototypeOf(rule);
      proto && proto !== Object.prototype;
      proto = Object.getPrototypeOf(proto)
    )
      names.push(proto.constructor.name);
    return names;
  };
  // Serialize a CSSStyleDeclaration as [toStringTag, cssText, length, [[name, value], ...]].
  const decl = (style) => {
    if (!style || typeof style !== "object") return style === undefined ? "<undefined>" : style;
    const pairs = [];
    for (let index = 0; index < style.length; index++)
      pairs.push([style[index], style.getPropertyValue(style[index])]);
    return [Object.prototype.toString.call(style), style.cssText, style.length, pairs];
  };
  const fieldNames = [
    "name",
    "selectorText",
    "keyText",
    "namespaceURI",
    "prefix",
    "syntax",
    "inherits",
    "initialValue",
    "system",
    "symbols",
    "additiveSymbols",
    "negative",
    "suffix",
    "range",
    "pad",
    "speakAs",
    "fallback",
  ];
  const attr = (rule, name) => {
    if (!(name in rule)) return "<absent>";
    const value = rule[name];
    return value === undefined ? "<undefined>" : value;
  };
  const describe = (rule) => ({
    ctor: rule.constructor.name,
    tag: Object.prototype.toString.call(rule),
    chain: chain(rule),
    type: rule.type,
    cssText: rule.cssText,
    parentStyleSheet: rule.parentStyleSheet === sheet,
    hasStyle: "style" in rule,
    style: "style" in rule ? decl(rule.style) : "<absent>",
    fields: fieldNames.map((name) => [name, attr(rule, name)]),
    children:
      rule.constructor.name === "CSSKeyframesRule"
        ? Array.from(rule.cssRules, (child) => [
            child.constructor.name,
            child.type,
            child.keyText,
            child.cssText,
            child.parentRule === rule,
            decl(child.style),
          ])
        : "<absent>",
  });
  const rules = Array.from(sheet.cssRules).map(describe);

  // CSSMarginRule nested in the second @page.
  const pageRule = sheet.cssRules[rules.findIndex((r) => r.ctor === "CSSPageRule" && r.cssText.indexOf("chapter") >= 0)];
  const marginRules =
    pageRule && "cssRules" in pageRule
      ? Array.from(pageRule.cssRules, describe)
      : "<absent>";

  // CSSKeyframesRule mutation surface.
  const kf = sheet.cssRules[rules.findIndex((r) => r.ctor === "CSSKeyframesRule")];
  const keyframes = {};
  if (kf) {
    keyframes.initial = Array.from(kf.cssRules, (child) => child.keyText);
    keyframes.length = kf.cssRules.length;
    keyframes.name = kf.name;
    keyframes.append = tryRun(() => {
      kf.appendRule("25% { opacity: 0.25 }");
      return [kf.cssRules.length, kf.cssRules[kf.cssRules.length - 1].keyText];
    });
    keyframes.find = tryRun(() => {
      const found = kf.findRule("25%");
      return [found ? found.keyText : null, found ? found.cssText : null];
    });
    keyframes.findMissing = tryRun(() => kf.findRule("99%"));
    keyframes.findNormalized = tryRun(() => {
      const found = kf.findRule("from");
      return found ? found.keyText : null;
    });
    keyframes.findMulti = tryRun(() => {
      const found = kf.findRule("50%,60%");
      return found ? found.keyText : null;
    });
    keyframes.delete = tryRun(() => {
      kf.deleteRule("25%");
      return [kf.cssRules.length, kf.findRule("25%")];
    });
    keyframes.rename = tryRun(() => {
      kf.name = "twirl";
      return [kf.name, kf.cssText.split("{")[0].trim()];
    });
    keyframes.cssText = kf.cssText;
  }

  // keyText percentage canonicalization (B5): Blink serializes a <percentage> key as a CSS
  // number (strip `+`, leading zeros, trailing fractional zeros; six significant digits), and
  // normalizes from/to. A fresh sheet keeps this independent of the mutation surface above.
  const canonStyle = document.createElement("style");
  document.head.append(canonStyle);
  const canonSheet = canonStyle.sheet;
  const keyTextCanon = {};
  for (const input of [
    "25.0%", "+25%", "025%", "0.50%", ".5%", "100.0%", "50.00%", "0025.50%", "1e1%",
    "from", "to", "FROM", "25.0%, 50%", "from, 50.0%",
  ]) {
    keyTextCanon[input] = tryRun(() => {
      const idx = canonSheet.insertRule("@keyframes c { " + input + " { opacity: 1 } }", canonSheet.cssRules.length);
      const rule = canonSheet.cssRules[idx];
      return rule.cssRules.length ? rule.cssRules[0].keyText : null;
    });
  }
  keyTextCanon.__setter = tryRun(() => {
    const idx = canonSheet.insertRule("@keyframes cs { 10% { opacity: 0 } }", canonSheet.cssRules.length);
    const child = canonSheet.cssRules[idx].cssRules[0];
    child.keyText = "25.0%";
    const first = child.keyText;
    child.keyText = "from";
    return [first, child.keyText];
  });

  // Invalid keyframe selectors (B5): a key that is not from/to/<percentage 0%-100%> is dropped at
  // parse (the @keyframes block holds no CSSKeyframeRule for it, so cssRules.length is 0 and the
  // read is null), and a multi-selector key with any invalid part drops wholesale. Setting
  // `.keyText` to an invalid key throws a SyntaxError DOMException and leaves the key unchanged.
  const keyTextInvalid = {};
  for (const input of ["-25%", "150%", "50", "abc%", "100.5%", "50%, 150%"]) {
    keyTextInvalid[input] = tryRun(() => {
      const idx = canonSheet.insertRule("@keyframes bad { " + input + " { opacity: 1 } }", canonSheet.cssRules.length);
      const rule = canonSheet.cssRules[idx];
      return rule.cssRules.length ? rule.cssRules[0].keyText : null;
    });
  }
  keyTextInvalid.__setterThrows = {};
  for (const bad of ["-25%", "150%", "50", "abc%", "100.5%"]) {
    keyTextInvalid.__setterThrows[bad] = tryRun(() => {
      const idx = canonSheet.insertRule("@keyframes cb { 10% { opacity: 0 } }", canonSheet.cssRules.length);
      const child = canonSheet.cssRules[idx].cssRules[0];
      child.keyText = bad;
      return child.keyText;
    });
  }

  const interfaces = [
    "CSSKeyframesRule",
    "CSSKeyframeRule",
    "CSSFontFaceRule",
    "CSSPageRule",
    "CSSCounterStyleRule",
    "CSSPropertyRule",
    "CSSNamespaceRule",
    "CSSMarginRule",
  ].map((name) => {
    const ctor = globalThis[name];
    if (typeof ctor !== "function") return [name, "<missing>"];
    const own = Object.getOwnPropertyNames(ctor.prototype)
      .filter((key) => key !== "constructor")
      .map((key) => {
        const descriptor = Object.getOwnPropertyDescriptor(ctor.prototype, key);
        return [key, descriptor.get ? "get" : "value", !!descriptor.set, descriptor.enumerable];
      })
      .sort((a, b) => (a[0] < b[0] ? -1 : 1));
    return [
      name,
      Object.getPrototypeOf(ctor).name,
      ctor.length,
      tryRun(() => new ctor()),
      Object.prototype.toString.call(ctor.prototype),
      own,
      Object.getOwnPropertyDescriptor(globalThis, name).enumerable,
    ];
  });

  const constants = [
    ["FONT_FACE_RULE", CSSRule.FONT_FACE_RULE],
    ["PAGE_RULE", CSSRule.PAGE_RULE],
    ["KEYFRAMES_RULE", CSSRule.KEYFRAMES_RULE],
    ["KEYFRAME_RULE", CSSRule.KEYFRAME_RULE],
    ["MARGIN_RULE", CSSRule.MARGIN_RULE],
    ["NAMESPACE_RULE", CSSRule.NAMESPACE_RULE],
    ["COUNTER_STYLE_RULE", CSSRule.COUNTER_STYLE_RULE],
  ];

  return { rules, marginRules, keyframes, keyTextCanon, keyTextInvalid, interfaces, constants };
})();
