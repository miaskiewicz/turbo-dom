// Fresh rules keep rejected setters from hiding behind earlier values.
(() => {
  const expressions = [
    'sin(1)', 'sin(90deg)', 'sin(100grad)', 'sin(0.25turn)', 'sin(1.57079632679rad)',
    'cos(1.57079632679rad)', 'cos(90deg)', 'cos(180deg)', 'cos(0)',
    'tan(45deg)', 'tan(90deg)', 'tan(-90deg)', 'tan(270deg)',
    'asin(0.5) / 1deg', 'acos(0) / 1deg', 'atan(1) / 1deg',
    'atan2(1, 1) / 1deg', 'atan2(1deg, 1turn) / 1deg',
    'sin(asin(0.5))', 'cos(acos(0.5))', 'tan(atan(0.5))',
    'sqrt(4)', 'sqrt(-1)', 'sqrt(calc(1 / 0))', 'sqrt(calc(0 / 0))',
    'pow(2, 3)', 'pow(-2, 3)', 'pow(-2, 0.5)', 'pow(0, -1)',
    'pow(1, infinity)', 'pow(-1, infinity)', 'exp(1)', 'exp(-infinity)',
    'log(1)', 'log(8, 2)', 'log(0)', 'log(-1)', 'log(infinity)', 'log(2, 1)',
    'hypot(3, 4)', 'hypot(infinity, NaN)', 'hypot(3deg, 4deg) / 1deg',
    'round(1.5)', 'round(nearest, -1.5)', 'round(up, -1.5)', 'round(down, 1.5)',
    'round(to-zero, -1.5)', 'round(5, 2)', 'round(-5, 2)', 'round(1, 0)',
    'round(1, infinity)', 'round(-1, infinity)', 'round(up, 0, infinity)',
    'round(down, 0, infinity)', 'round(infinity, 2)', 'round(2, -1)',
    'mod(5, 2)', 'mod(-5, 2)', 'mod(5, -2)', 'mod(-5, -2)',
    'rem(5, 2)', 'rem(-5, 2)', 'rem(5, -2)', 'rem(-5, -2)',
    'mod(1, infinity)', 'mod(-1, infinity)', 'rem(1, infinity)', 'mod(infinity, 2)',
    '1 / round(-0.1)', '1 / rem(-4, 2)', '1 / mod(-4, 2)',
    'sin(1px)', 'sqrt(4deg)', 'pow(1deg, 2)', 'sin(1deg + 1)',
    'sin(1deg + 1rad)', 'cos(calc(pi / 2))', 'sin(calc(pi / 2))',
    '1deg / 1deg', '1px / 1px', 'sign(-1deg)', 'abs(-2deg) / 1deg',
    'min(1deg, 0.5turn) / 1deg', 'clamp(1deg, 2deg, 3deg) / 1deg',
    'sqrt()', 'sin(1,2)', 'round(bogus, 1)', 'atan2(1deg, 1)',
    'sin(infinity)', 'sin(NaN)', 'asin(2)', 'log(0, 0)', 'pow(NaN, 0)'
  ];
  const rows = [];
  for (const depth of [0, 1, 13, 40, 60, 64, 65]) {
    for (const expression of expressions) {
      const style = document.createElement('style');
      style.textContent = '@counter-style fresh { system: fixed 1; symbols: "a"; }';
      document.head.append(style);
      try {
        const rule = style.sheet.cssRules[0];
        const input = 'calc('.repeat(depth) + expression + ')'.repeat(depth) + ' "0"';
        rule.pad = input;
        rows.push({ depth, expression, input, value: rule.pad });
      } finally { style.remove(); }
    }
  }
  return JSON.stringify(rows);
})()
