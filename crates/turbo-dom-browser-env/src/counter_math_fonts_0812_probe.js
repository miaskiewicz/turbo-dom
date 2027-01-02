(() => {
  const initialFontPx = parseFloat(getComputedStyle(document.body).fontSize);
  const rows=[];
  for(const [field,input] of [
    [
        "pad",
        "calc(2 * 1em / 1px) \"x\""
    ],
    [
        "pad",
        "calc(1em * 2 / 1px) \"x\""
    ],
    [
        "pad",
        "calc(1em / 2 / 1px) \"x\""
    ],
    [
        "pad",
        "calc((1em + 1em) / 1px) \"x\""
    ],
    [
        "pad",
        "calc((2em - 1em) / 1px) \"x\""
    ],
    [
        "pad",
        "calc(1rem / 1px) \"x\""
    ],
    [
        "pad",
        "calc(1ex / 1px) \"x\""
    ],
    [
        "range",
        "calc(2 * 1em / 1px) 40"
    ],
    [
        "range",
        "calc(1em * 2 / 1px) 40"
    ],
    [
        "range",
        "calc(1em / 2 / 1px) 10"
    ],
    [
        "range",
        "calc((1em + 1em) / 1px) 40"
    ],
    [
        "range",
        "calc((2em - 1em) / 1px) 20"
    ],
    [
        "range",
        "calc(1rem / 1px) 20"
    ],
    [
        "range",
        "calc(1em / 1px) 20"
    ],
    [
        "range",
        "calc(1em / 1px) 10"
    ],
    [
        "additiveSymbols",
        "calc(2 * 1em / 1px) \"a\", 20 \"b\""
    ]
]) {
    const style=document.createElement('style');
    style.textContent='@counter-style fresh {system:fixed 1;symbols:"a"}';
    document.head.append(style);
    try {const rule=style.sheet.cssRules[0],before=rule[field];rule[field]=input;rows.push({field,input,before,value:rule[field]});}
    finally {style.remove();}
  }
  return JSON.stringify({initialFontPx,rows});
})()
