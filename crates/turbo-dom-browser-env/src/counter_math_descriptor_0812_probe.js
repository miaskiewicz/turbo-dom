(() => {
  const cases = [
    [
        "pad",
        "2 \"x\""
    ],
    [
        "pad",
        "-2 \"x\""
    ],
    [
        "pad",
        "calc(-2) \"x\""
    ],
    [
        "pad",
        "calc(tan(-270deg)) \"x\""
    ],
    [
        "pad",
        "calc(round(1em,1em) / 1px) \"x\""
    ],
    [
        "pad",
        "calc(round(1px / 1px,1em / 1px)) \"x\""
    ],
    [
        "pad",
        "calc(round(1px / 1px,1px / 1px)) \"x\""
    ],
    [
        "range",
        "0 10"
    ],
    [
        "range",
        "2 1"
    ],
    [
        "range",
        "infinite infinite"
    ],
    [
        "range",
        "infinite 0, 1 infinite"
    ],
    [
        "range",
        "calc(1em / 1px) 10"
    ],
    [
        "range",
        "calc(1em / 1px) calc(2em / 1px)"
    ],
    [
        "range",
        "calc(2px / 1px) calc(1px / 1px)"
    ],
    [
        "range",
        "calc(2) calc(1)"
    ],
    [
        "additiveSymbols",
        "2 \"a\", 1 \"b\""
    ],
    [
        "additiveSymbols",
        "1 \"a\", 2 \"b\""
    ],
    [
        "additiveSymbols",
        "2 \"a\", 2 \"b\""
    ],
    [
        "additiveSymbols",
        "calc(1em / 1px) \"a\", 1 \"b\""
    ],
    [
        "additiveSymbols",
        "2 \"a\", calc(1em / 1px) \"b\""
    ],
    [
        "additiveSymbols",
        "calc(1) \"a\", calc(2) \"b\""
    ],
    [
        "system",
        "fixed calc(1em / 1px)"
    ],
    [
        "system",
        "fixed calc(sqrt(4))"
    ],
    [
        "system",
        "fixed calc(1px)"
    ],
    [
        "pad",
        "calc(1px) \"x\""
    ]
];
  const rows=[];
  for(const [field,input] of cases) {
    const style=document.createElement('style');
    style.textContent='@counter-style fresh {system:fixed 1;symbols:"a"}';
    document.head.append(style);
    try {const rule=style.sheet.cssRules[0],before=rule[field];rule[field]=input;rows.push({field,input,before,value:rule[field]});}
    finally {style.remove();}
  }
  return JSON.stringify(rows);
})()
