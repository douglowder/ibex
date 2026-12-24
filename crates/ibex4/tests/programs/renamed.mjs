// Errors that the program renames.
class H extends Error { constructor(m) { super(m); this.name = 'H'; this.code = 5; } } const h = new H('x');
console.log(Object.keys(h), JSON.stringify(h), Object.hasOwn(h, 'name'), Object.entries(h), String(h));
class I extends Error { name = 'II'; } const i = new I('x'); console.log(Object.keys(i), JSON.stringify(i), i.name, String(i));
const e = new TypeError('t'); console.log(Object.hasOwn(e, 'name'), Object.keys(e)); e.name = 'Mine'; console.log(Object.hasOwn(e, 'name'), Object.keys(e), String(e), JSON.stringify(e), { ...e });
const f = new Error('u'); f.message = 'changed'; console.log(Object.keys(f), f.message, String(f)); f.stack = 'none'; console.log(Object.keys(f), f.stack);
for (const k in h) console.log(k);
function mk(n) { const e = new Error('q'); if (n) e.name = n; return e; } for (const x of [mk(0), mk('N')]) console.log(Object.keys(x), String(x), x.name);
