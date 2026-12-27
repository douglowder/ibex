// `WeakMap` and `WeakSet`.
const tell = (f) => { try { return f(); } catch (e) { return e.name + ": " + e.message; } };
const m = new WeakMap(), s = new WeakSet(), k = {}, k2 = [], k3 = () => 1;
console.log(m, s, String(m), String(s), JSON.stringify(m), Object.keys(m), typeof m, m instanceof WeakMap, s instanceof Object);
console.log(m.set(k, 1) === m, s.add(k) === s, m.get(k), s.has(k), m.has(k2), m.get(k2), m.delete(k), m.delete(k), m.has(k));
for (const bad of [1, "a", null, undefined, true, Symbol.for("x")]) console.log(tell(() => m.set(bad, 1)), "|", tell(() => s.add(bad)), "|", tell(() => m.get(bad)), tell(() => m.has(bad)), tell(() => m.delete(bad)), tell(() => s.has(bad)));
const y = Symbol("own"); m.set(y, 5); console.log(m.get(y), m.has(Symbol("own")), m.has(Symbol.iterator)); m.set(Symbol.iterator, 2); console.log(m.get(Symbol.iterator));
console.log(tell(() => new WeakMap([1])), "|", tell(() => new WeakMap([[1, 2]])), "|", tell(() => new WeakSet([1])), "|", tell(() => new WeakMap(null)), tell(() => new WeakSet(undefined)));
console.log(tell(() => WeakMap.prototype.get.call(new Map(), k)), "|", tell(() => WeakSet.prototype.add.call(m, k)), "|", tell(() => WeakMap.prototype.set.call({}, k, 1)), "|", tell(() => WeakMap.prototype.has.call(null, k)));
console.log(WeakMap.name, WeakMap.length, WeakSet.length, WeakMap.prototype[Symbol.toStringTag], m[Symbol.toStringTag], m.size, m.clear, m.forEach, m.keys, m[Symbol.iterator]);
console.log(tell(() => { for (const x of m); }), "|", tell(() => [...s]));
m.extra = 1; console.log(m, Object.keys(m), { a: m }, [s], m.extra, m.other, "extra" in m, delete m.extra, m);
console.log(WeakMap.prototype, WeakSet.prototype, Object.prototype.toString.call(m), Object.prototype.toString.call(s), Object.getPrototypeOf(m) === WeakMap.prototype, m.constructor === WeakMap, m.toString === Object.prototype.toString);
console.log(new WeakMap([[k, 1], [k2, 2]]).get(k2), new WeakSet([k, k2, k]).has(k), new WeakSet(new Set([k3])).has(k3), new WeakMap(new Map([[k, 7]])).get(k));
console.log(WeakMap.prototype.set.length, WeakMap.prototype.get.name, WeakSet.prototype.add.length, WeakMap, WeakSet, [WeakMap], Object.isExtensible(m), Object.isFrozen(m), { ...m }, "get" in m, "add" in m);
// Values stay as long as their keys do, through other weak maps too.
const keep = [], chain = new WeakMap(), far = new WeakMap();
for (let i = 0; i < 300; i++) {
  const a = { i }, b = { i: i * 2 }, c = [i];
  chain.set(a, b); far.set(b, c); chain.set(c, { last: i, text: "t" + i });
  if (i % 3 === 0) keep.push(a);
}
let junk = []; for (let i = 0; i < 40000; i++) { junk.push({ i, list: [i, i + 1] }); if (junk.length > 1000) junk = []; }
let good = 0; for (const a of keep) { const c = far.get(chain.get(a)), l = chain.get(c); if (c[0] === a.i && l.last === a.i && l.text === "t" + a.i) good++; }
console.log(good, keep.length);
// Many keys come and go.
const ages = new WeakMap(); let old = [], sum = 0;
for (let r = 0; r < 60; r++) {
  const now = Array.from({ length: 100 }, (_, i) => ({ r, i }));
  for (const x of now) ages.set(x, x.r * 100 + x.i);
  for (const x of old) { sum += ages.get(x); if (x.i % 2) ages.delete(x); }
  old = now.filter((x) => ages.has(x) && x.i % 5 !== 0);
}
console.log(sum, old.length, old.every((x) => ages.get(x) === x.r * 100 + x.i));
// A new object has no entry, whatever was at its place in memory before.
const past = new WeakMap(), marks = new WeakSet(); let ghosts = 0;
for (let i = 0; i < 60000; i++) { const x = { i }; if (past.has(x) || marks.has(x)) ghosts++; past.set(x, [i]); marks.add(x); }
console.log(ghosts);
// Private data and caches, as programs use them.
const inner = new WeakMap();
class Counter { constructor(n) { inner.set(this, { n }); } up() { return ++inner.get(this).n; } }
const c1 = new Counter(5), c2 = new Counter(50); c1.up(); console.log(c1.up(), c2.up(), c1);
let cache0; const memo = (f) => (a, b) => { cache0 ??= new WeakMap(); let one = cache0.get(a); if (one === undefined) { one = new WeakMap(); cache0.set(a, one); } let r = one.get(b); if (r === undefined) { r = f(a, b); one.set(b, r); } return r; };
let calls = 0; const pairUp = memo((a, b) => { calls++; return { a, b }; }); const p = { p: 1 }, q = { q: 2 };
console.log(pairUp(p, q) === pairUp(p, q), pairUp(q, p) === pairUp(p, q), calls, pairUp(p, q));
const seen = new WeakSet(); const walk = (o) => { if (seen.has(o)) return "again"; seen.add(o); return Object.values(o).map((x) => typeof x === "object" && x ? walk(x) : x); }; const loop = { a: 1, b: { c: 2 } }; loop.self = loop; console.log(walk(loop));
const pick = (l, i) => l[i % l.length]; for (let i = 0; i < 4; i++) { const w = pick([new Map([[k, "map"]]), new WeakMap([[k, "weak"]])], i); console.log(w.get(k), w.has(k2), typeof w.size, w); }
