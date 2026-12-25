(() => {
  const expressions = [
    "1 + 1",
    "(3 + 5) * 2",
    "1 - 2",
    "1e-50",
    "e",
    "(1)",
    "2 * 1deg / 1deg",
    "2deg * 2 / 1deg",
    "(1px / 1px) * 2",
    "sin(1deg * 1deg)",
    "sin(1 / 1deg)",
    "sin(1s)",
    "sin(1hz)",
    "sin(1dpi)",
    "1px + 1",
    "1s + 1",
    "1hz + 1",
    "1dppx + 1",
    "1s",
    "1hz",
    "1dppx",
    "sin(-200deg)",
    "sign(NaN)",
    "round(NaN,1)",
    "round(1,NaN)",
    "round(up,1,infinity)",
    "round(down,-1,infinity)",
    "round(1.1)",
    "round(-1.1)",
    "round(1e38,1e-320)",
    "mod(NaN,1)",
    "mod(1,NaN)",
    "mod(1,0)",
    "log(2,-1)",
    "unknown(1)",
    "#fff",
    "1 2",
    "1 + unknown",
    "1/**/+/**/1",
    "hypot(1px / 1px,1)",
    "hypot(1,2px / 1px)",
    "min(1px / 1px,1)",
    "min(1,2px / 1px)",
    "min(1em,2px)",
    "1in / 1px",
    "1mm / 1px",
    "1q / 1px",
    "1pt / 1px",
    "1pc / 1px",
    "1dpcm / 1dppx",
    "hypot(NaN,1)",
    "hypot(1,NaN)",
    "round(1px / 1px,1)",
    "1 / sin(-0)",
    "1 / tan(-0)",
    "1 / sign(-0)",
    "1 / mod(-4,-2)",
    "1 / rem(-4,2)"
];
  const rows = [];
  for (const depth of [1, 13]) for (const expression of expressions) {
    const style=document.createElement('style');
    style.textContent='@counter-style fresh {system:fixed 1;symbols:"a"}';
    document.head.append(style);
    try { const rule=style.sheet.cssRules[0];
      const input='calc('.repeat(depth)+expression+')'.repeat(depth)+' "0"';
      rule.pad=input;rows.push({depth,expression,input,value:rule.pad});
    } finally {style.remove();}
  }
  return JSON.stringify(rows);
})()
