// Spreads of values that may not be objects.
let n = 0; const tick = () => ++n;
const make = () => ({ x: 1, ...(tick() % 2 === 0 && { a: 8 }), ...(n % 3 && { b: 'text' }), ...(n > 4 ? 7 : { c: n }), ...(n % 2 ? '' : { d: [n] }), y: 2 });
for (let i = 0; i < 6; i++) { const o = make(); console.log(o, o.a, o.b, o.c, o.d, 'a' in o, Object.keys(o).join()); }
const pick = (o) => { const { a = 'none', ...rest } = o; return [a, rest]; }; for (let i = 0; i < 4; i++) console.log(pick(make()));
const opts = (debug, extra) => ({ level: 1, ...(debug && { debug, level: 2 }), ...extra }); console.log(opts(true), opts(false), opts(0, { z: 1 }), opts('yes', null).debug, opts('').debug, opts(false).level);
const f = (o) => { const { q, ...r } = o; return r.w; }; console.log(f({ q: 1, ...(tick() > 0 && { w: 5 }) }), f({ q: 1, ...(tick() < 0 && { w: 5 }) }));
// Some objects have a property that others lack, and one after it is removed.
class C { constructor(x) { if (x) this.d = x; this.c = x; } } const all = [new C(0), new C(1), new C(2)]; delete all[1].c;
for (const o of all) { const { d, ...rest } = o; console.log(Object.keys(o), d, rest, { ...o }, o.c); }
