(() => {
  const expressions = [
    '1rad / 1rad', '(1rad + 1rad) / 1rad', '(1deg + 1rad) / 1rad',
    '(1px + 1px) / 1px', '1em / 1px', '1em / 1em', '(1em + 1px) / 1px',
    '1cm / 1px', '1s / 1ms', '1Hz / 1kHz', '1dppx / 1dpi', '1fr / 1fr',
    'sin(1px / 1px)', 'sin(1deg / 1deg)', 'pow(1deg / 1deg,2)',
    '(1deg / 1deg) + 1', '1 + (1deg / 1deg)', 'sin(asin(2))',
    'atan2(1px,2px) / 1deg', 'sign(1px)', 'sign(1em)', 'sign(-1em)',
    'sign(0em)', 'abs(-1em) / 1em', 'min(1px,2em) / 1px',
    'max(1px,2em) / 1px', 'clamp(1px,2em,3px) / 1px',
    'hypot(1px,2em) / 1px', 'round(1px / 1px)',
    'round(nearest,1px / 1px)', 'round(up,1px / 1px)',
    'round(down,1px / 1px,2)', 'round(to-zero,1px / 1px,2)',
    '1 / tan(180deg)', '1 / tan(-180deg)', '1 / tan(360deg)',
    '1 / tan(-360deg)', '1 / tan(540deg)', '1 / tan(-540deg)',
    '1 / sin(180deg)', '1 / sin(-180deg)', '1 / cos(270deg)',
    '1 / cos(-270deg)', 'sin(1e999)', 'cos(1e999)', 'tan(1e999)',
    'cos(1e999deg)', 'pow(NaN,0)', 'pow(1,NaN)', 'log(2,0)',
    'log(0,0)', 'log(1,0)', 'log(0,0.5)', 'log(infinity,0.5)',
    'round(up,-1,infinity)', 'round(down,1,infinity)',
    'round(nearest,infinity,infinity)', 'mod(-0,infinity)',
    'rem(-0,infinity)', 'hypot(infinity,NaN)', 'atan2(1em,2px) / 1deg'
  ];
  const rows = [];
  for (const depth of [1, 13, 60]) for (const expression of expressions) {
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
