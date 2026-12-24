// Properties that hold a value first and get a getter later, or the other way round, next to others of the same object.
const gets = (o, n) => Object.defineProperty(o, n, { get() { return 'got ' + n; }, configurable: true, enumerable: true }), keep = [];
const all = [{ d: 0, undefined, w: true, n: -3 }, { w: 1.5, d: 'text', n: [1] }, { n: 2 ** 40, x: 1, w: {} }, { q: null, w: 'w', z: 0.5, d: 3 }];
for (const o of all) console.log(o);
gets(all[0], 'w'); gets(all[1], 'd'); gets(all[2], 'x'); for (let i = 0; i < 500; i++) keep.push({ i, a: [i] });
for (const o of all) console.log(Object.keys(o), o.w, o.d, o.n, o.x, o.z, o.undefined, { ...o });
Object.defineProperty(all[0], 'w', { value: 5 }); all[0].d = 'long'; all[0].n = 0.25; console.log(all[0], all[0].w);
const e = new Error('m'); e.a = 1; e.b = 2.5; gets(e, 'message'); gets(e, 'b'); console.log(e.message, e.a, e.b, Object.keys(e)); e.a = 'other'; console.log(e.a, e.message);
class P { p = 1; q = [2]; r = 'r'; } const p = new P(), p2 = new P(); gets(p, 'q'); gets(p, 'p'); console.log(p.p, p.q, p.r, p2, Object.keys(p)); p.r = 7; console.log(p.r, p.q);
const h = { get g() { return this.v; }, v: 1, set s(x) { this.v = x; } }; h.s = 'set'; console.log(h.g, h.v, Object.keys(h)); Object.defineProperty(h, 'g', { value: 3, writable: true }); h.g = 4.5; console.log(h.g, h.v, h);
