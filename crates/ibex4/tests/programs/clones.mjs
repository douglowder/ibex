// Clones: methods that make them from `this`, and what they're given on top.
class Base {
  constructor(d = {}) { this.raws = {}; for (const k in d) this[k] = d[k]; }
  clone(over = {}) { const c = new this.constructor(); for (const k in this) if (k !== "raws") c[k] = this[k]; for (const k in over) c[k] = over[k]; return c; }
  with(k, x) { return this.clone({ [k]: x }); }
}
class Word extends Base { constructor(d) { super(d); this.type = "word"; } }
class Pair extends Base { constructor(d) { super(d); this.type = "pair"; if (!this.kids) this.kids = []; } get first() { return this.kids[0]; } }
class Late extends Pair { constructor(d) { super(d); this.type = "late"; this.at = d?.at ?? -1; } }
const w = new Word({ value: "x" }), p = new Pair({ kids: [w], open: "(" }), l = new Late({ at: 5, extra: true });
const work = [[w, { value: "y" }], [p, {}], [l, { at: 7 }], [p, { open: "[" }], [w]], out = [];
while (work.length) {
  const [n, over] = work.shift(), c = n.clone(over);
  out.push(c);
  if (c.kids?.length) work.push([w, { value: "in" + work.length }]);
}
for (const c of out) console.log(c.type, c instanceof Pair, JSON.stringify(c));
console.log(JSON.stringify([w.with("value", 1), l.with("none", null), p.with("open", undefined)]));
const tell = (x) => { if (x.kids) return "kids " + x.kids.length; else if (x.value || x.at) return "leaf " + (x.value ?? x.at); return "none"; };
for (const c of [...out, new Base(), new Base({ at: 3 })]) console.log(tell(c), c.first?.type);
// What some of the objects that are listed don't have, among numbers.
{
  class Box { constructor(size) { this.size = size; } clone(over) { const c = new this.constructor(1); for (const k of Object.keys(over)) c[k] = over[k] * 2; return c; } }
  const n = new Box(2), get = (f) => { try { return JSON.stringify(f()); } catch (e) { return e.name; } };
  console.log(get(() => n.clone({ size: 3.5, value: 7 })), get(() => { let c = n; for (let i = 0; i < 3; i++) c = c.clone({ value: i }); return c; }), get(() => n.clone({})));
}
{
  const DEFAULTS = { size: false }, sum = (over) => { let s = 0; for (const k of Object.keys(over)) { const x = over[k]; s += x; } return s; };
  let t = 0;
  for (let i = 0; i < 4; i++) t += sum({ value: i });
  console.log(sum({ size: 3.5, value: 7 }), t, sum({ size: 1 }), DEFAULTS.size);
}
{
  const one = (over) => { let s = ""; for (const k in over) { const x = over[k]; s += k + typeof x + x; } return s; };
  console.log(one({ size: 2.5 }), one({}), one({ size: 1 }));
}
