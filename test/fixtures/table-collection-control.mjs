export function probe(w) {
 const d=w.document,html='http://www.w3.org/1999/xhtml',out={},ids=list=>Array.from(list,e=>e.id||e.localName),error=fn=>{try{fn();return 'ok'}catch(e){return e.name}};
 const t=d.createElement('table');d.body.append(t);
 const foot=d.createElement('tfoot'),body=d.createElement('tbody'),head=d.createElement('thead');
 const row=(id)=>{const r=d.createElement('tr');r.id=id;r.append(d.createElement('td'),d.createElement('th'));return r};
 foot.append(row('f'));body.append(row('b'));head.append(row('h'));t.append(foot,body,head,row('direct'));
 out.order=ids(t.rows);out.bodies=ids(t.tBodies);out.same=[t.rows===t.rows,t.tBodies===t.tBodies,body.rows===body.rows,t.rows[0].cells===t.rows[0].cells];
 out.types=[['table','HTMLTableElement'],['thead','HTMLTableSectionElement'],['tbody','HTMLTableSectionElement'],['tfoot','HTMLTableSectionElement'],['tr','HTMLTableRowElement'],['td','HTMLTableCellElement'],['th','HTMLTableCellElement']].map(([tag,name])=>{const el=d.createElement(tag);return[tag,el.constructor===w[name],Object.getPrototypeOf(el)===w[name].prototype,error(()=>new w[name]()),el.cloneNode() instanceof w[name],d.createElementNS(html,tag) instanceof w[name]]});
 const rows=t.rows,cells=body.rows[0].cells,bodies=t.tBodies;
 const nested=d.createElement('table');nested.append(row('nested'));cells[0].append(nested);out.nested=ids(rows);
 const foreign=d.createElementNS('urn:foreign','tr');t.append(foreign);body.rows[0].append(d.createElementNS('urn:foreign','td'));out.foreign=[ids(rows),ids(cells)];
 t.append(body);out.moved=ids(rows);body.append(row('b2'));out.live=[ids(rows),ids(body.rows),ids(bodies)];
 out.named=rows.namedItem('b2')===body.rows[1];t.deleteRow(-1);out.deletedLast=ids(rows);t.deleteRow(0);out.deletedFirst=ids(rows);
 out.indices=[-2,99,-1,-1,-1].map(n=>error(()=>t.deleteRow(n)));out.empty=ids(rows);
 const method=w.HTMLTableElement.prototype.deleteRow,get=Object.getOwnPropertyDescriptor(w.HTMLTableElement.prototype,'rows').get;
 out.callables=[method,get].map(fn=>[fn.name,fn.length,Object.hasOwn(fn,'prototype'),error(()=>Reflect.construct(Object,[],fn))]);
 out.brand=[error(()=>get.call({})),error(()=>get.call(d.createElement('div'))),error(()=>get.call(d.createElementNS('urn:foreign','table'))),error(()=>method.call({},0))];
 const one=d.createElement('table');one.append(row('one'));out.coercion=[error(()=>one.deleteRow()),error(()=>one.deleteRow(Symbol())),error(()=>one.deleteRow(1n)),error(()=>one.deleteRow(4294967296)),one.rows.length,error(()=>one.deleteRow(-1))];
 return out;
}
