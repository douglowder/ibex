// Classes that extend `Map`, `Set`, `WeakMap` and `WeakSet`.
const tell = (f) => { try { return f(); } catch (e) { return e.name + ": " + e.message; } };
class Lists extends Map {
  get [Symbol.toStringTag]() { return "Lists"; }
  add(key, item) { const l = this.get(key); if (l === undefined) this.set(key, [item]); else l.push(item); return this; }
}
const l = new Lists().add("a", 1).add("b", 2).add("a", 3);
console.log(l, l.size, l.get("a"), [...l], [...l.keys()], [...l.values()], [...l.entries()], l.has("b"), l.has("c"), l.delete("b"), l.size);
for (const [k, v] of l) console.log(k, v);
l.forEach((v, k, m) => console.log(v, k, m === l));
l.forEach(function (v) { console.log(this.x, v); }, { x: 9 });
console.log(l instanceof Lists, l instanceof Map, l instanceof Set, l instanceof Object, Object.prototype.toString.call(l), String(l), JSON.stringify(l), Object.keys(l), typeof l);
console.log(Object.getPrototypeOf(Lists) === Map, Object.getPrototypeOf(Lists.prototype) === Map.prototype, Object.getPrototypeOf(l) === Lists.prototype, l.constructor === Lists, Map.prototype.isPrototypeOf(l), Lists.name, Lists.length, Lists);
class Counted extends Map {
  #sets = 0; label = "c";
  constructor(items) { super(items); this.done = true; }
  set(k, v) { this.#sets = (this.#sets ?? 0) + 1; return super.set(k, v); }
  get sets() { return this.#sets; }
  get(k) { return super.get(k) ?? "none"; }
}
const c = new Counted(); c.set(1, 2).set(1, 3).set({}, 4); console.log(c, c.sets, c.get(1), c.get(5), Object.keys(c), Object.entries(c), { ...c }, "size" in c, "label" in c);
class Plain extends Map { } console.log(new Plain([[1, 2], [3, 4]]), new Plain(null).size, new Plain(new Map([["x", 1]])), new Plain(new Plain([[5, 6]])).get(5), new Map(new Plain([[7, 8]])));
console.log(tell(() => new Plain([1])), "|", tell(() => new Plain([[1, 2], "ab"])), "|", tell(() => new Plain().forEach(3)), "|", tell(() => Plain()));
class Deeper extends Plain { has(k) { return super.has(k) || k === "always"; } } const d = new Deeper([[1, 1]]); console.log(d, d.has("always"), d.has(1), d.has(2), d instanceof Plain, d instanceof Map);
class Unique extends Set { addAll(xs) { for (const x of xs) this.add(x); return this; } union2(o) { return new Unique([...this, ...o]); } }
const u = new Unique([1, 2, 2]).addAll([3, 3, 4]); console.log(u, u.size, u.union2(new Set([9])), [...u].map((x) => x * 2), u.delete(1), [...u.entries()], Math.max(...u), Array.from(u), new Set(u));
u.forEach((v, k, s) => { if (v === k && s === u) u.last = v; }); console.log(u, u.last, u instanceof Set, u instanceof Map); u.clear(); console.log(u, u.size, [...u]);
class Tagged extends Set { constructor() { super(); this.add("first"); } add(x) { return super.add(`<${x}>`); } } console.log(new Tagged().add("b"));
class Hidden extends WeakMap { get(k) { return super.get(k) ?? "none"; } } const h = new Hidden(), key = {}; console.log(h, h.get(key), h.set(key, 5) === h, h.get(key), h.has(key), h instanceof WeakMap, h.delete(key), h.get(key), tell(() => h.set(1, 2)));
class Marks extends WeakSet { mark(x) { return this.has(x) ? false : (this.add(x), true); } } const m = new Marks([key]); console.log(m, m.mark(key), m.mark({}), m instanceof WeakSet, tell(() => m.add("x")));
// Next to plain ones, through the same code.
const count = (m) => { let n = 0; for (const [, v] of m) n += v.length; return n + m.size; };
const all = [new Map([["p", "abc"]]), new Lists().add("q", 1).add("q", 2), new Plain([["r", "abcd"]])]; console.log(all.map(count), all.map((m) => m.get("q")), all.map((m) => m instanceof Map), all);
const group = (items, f, Kind) => { const g = new Kind(); for (const x of items) { const k = f(x); if (g.has(k)) g.get(k).push(x); else g.set(k, [x]); } return g; };
console.log(group([1, 2, 3, 4], (x) => x % 2 ? "odd" : "even", Map), group([1, 2, 3, 4], (x) => x > 2, Plain));
console.log(Lists.groupBy([1, 2, 3], (x) => x % 2), { deep: { deeper: { l: new Plain([[1, 2]]), e: new Plain(), u: new Unique([1]) } } }, [new Plain()], tell(() => Lists.prototype.size), tell(() => Plain.prototype.get.call({}, 1)));
const big = new Lists(); for (let i = 0; i < 20000; i++) big.add(i % 100, i); let sum = 0; for (const [k, v] of big) sum += k * v.length; console.log(big.size, sum, big.get(7).length);
