// Methods of built-in classes called on something else, and what only some iterators have.
const hide = (x) => (Date.now() > 0 ? x : null);
const t = (f) => { try { const x = f(); console.log(x instanceof Map ? "map" : x instanceof Set ? "set" : typeof x === "object" && x !== null && !Array.isArray(x) ? "object" : x); } catch (e) { console.log(e.name, e.message); } };
// Each method only works on what it belongs to, also when that's not known before.
const all = [new Map([[1, "one"]]), new Set([1]), new WeakMap(), new WeakSet(), [1], { 1: "x" }, "1", 1, null, undefined];
for (const x of all) {
  t(() => Map.prototype.get.call(x, 1)); t(() => Map.prototype.set.call(x, 1, 2)); t(() => Map.prototype.has.call(x, 1)); t(() => Map.prototype.delete.call(x, 5));
  t(() => Set.prototype.has.call(x, 1)); t(() => Set.prototype.add.call(x, 2)); t(() => Set.prototype.delete.call(x, 2)); t(() => Set.prototype.forEach.call(x, (y) => console.log("each", y)));
  t(() => [...Map.prototype.keys.call(x)]); t(() => [...Set.prototype.values.call(x)]); t(() => [...Map.prototype.entries.call(x)].join()); t(() => Map.prototype.forEach.call(x, (y, k) => console.log(k, y)));
  t(() => WeakMap.prototype.get.call(x, all)); t(() => WeakSet.prototype.has.call(x, all));
}
t(() => Map.prototype.clear.call(new Set([1]))); t(() => Set.prototype.clear.call(new Map()));
const { get, has } = Map.prototype;
t(() => get.call(hide(new Set([1])), 1)); t(() => has.call(hide(new Map([[1, 1]])), 1));
{
  const o = { each: Map.prototype.forEach, keys: Map.prototype.keys, get: Map.prototype.get, all: Set.prototype.values };
  t(() => o.each(() => console.log("never")));
  t(() => o.each(5));
  t(() => [...o.keys()]);
  t(() => o.get(1));
  t(() => [...o.all()]);
  const m = new Map([[1, 2], [3, 4]]);
  m.own = Set.prototype.forEach; m.has2 = Set.prototype.has; m.each = Map.prototype.forEach;
  t(() => m.own((x) => console.log(x)));
  t(() => m.has2(1));
  m.each((x, k, all) => console.log(x, k, all === m));
  const s = new Set([5]);
  s.keys2 = Map.prototype.keys;
  t(() => [...s.keys2()]);
  // The function is only looked at after what it's called on.
  t(() => Map.prototype.forEach.call([], 1));
  t(() => Map.prototype.forEach.call(m, 1));
  for (const x of [m, s, m, 7]) t(() => { let n = 0; Map.prototype.forEach.call(x, (y, k) => { n += y * k; }); return n; });
  for (const x of [m, s, m, "ab"]) t(() => { let n = 0; for (const [k, y] of Map.prototype.entries.call(x)) n += y * k; return n; });
  class M extends Map { sum() { let n = 0; this.forEach((x) => { n += x; }); return n; } }
  console.log(new M([[1, 5], [2, 6]]).sum());
}
// Only generators can be told to stop.
function* g() { try { yield 1; yield 2; } finally { console.log("stopped"); } }
for (const it of [[1, 2].values(), new Map([[1, 2]]).entries(), new Set([1]).keys(), "ab"[Symbol.iterator](), g()]) {
  console.log(typeof it.next, typeof it.return, typeof it.throw, "return" in it, "throw" in it, "next" in it, it.return === undefined);
  it.next();
  t(() => it.return(5).value);
  t(() => it.return?.(6)?.value);
  console.log(it.next().done, it[hide("return")] === undefined, typeof it[hide("next")]);
}
for (const x of g()) { console.log(x); break; }
for (const x of [1, 2].values()) { console.log(x); break; }
const [first] = new Set(["a", "b"]).values(); console.log(first);
