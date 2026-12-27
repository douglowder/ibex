// `Promise.any`, `AggregateError`, `WeakRef` and `FinalizationRegistry`.
// Promise any.
{
const later = (x, n) => new Promise((ok, no) => { let p = Promise.resolve(); for (let i = 0; i < n; i++) p = p.then(() => {}); p.then(() => x instanceof Error ? no(x) : ok(x)); });
console.log(await Promise.any([later(new Error("a"), 1), later("b", 5), later("c", 2)]));
try { await Promise.any([later(new Error("a"), 3), Promise.reject(new TypeError("b"))]); } catch (e) { console.log(e.name, e.message, e.errors.map((x) => x.name + x.message), e instanceof AggregateError, e instanceof Error); }
try { await Promise.any([]); } catch (e) { console.log(e.constructor.name, e.errors); }
console.log(await Promise.any([1, Promise.reject(2)]), await Promise.any(new Set([later(3, 1)])));
}
// Promise any alone.
{
const x = await Promise.any([Promise.reject(1), Promise.resolve(2)]); console.log(x);
}
// Aggregate error.
{
const e = new AggregateError([new Error("x"), 5], "both", { cause: "c" }); console.log(e.name, e.message, e.errors.length, e.cause, Object.keys(e), String(e), "errors" in e);
class Many extends AggregateError { constructor(list) { super(list, `${list.length} problems`); this.name = "Many"; } } const m = new Many([1, 2]); console.log(String(m), m.errors, m instanceof AggregateError);
}
// Weak ref.
{
const o = { a: 1 }; const w = new WeakRef(o); console.log(w.deref() === o, w.deref()?.a, w instanceof WeakRef, String(w)); try { new WeakRef(1); } catch (e) { console.log(e.name); }
}
// Weak ref cache.
{
class Cache { #m = new Map(); #r = new FinalizationRegistry((k) => this.#m.delete(k)); get(k, make) { const old = this.#m.get(k)?.deref(); if (old) return old; const v = make(k); this.#m.set(k, new WeakRef(v)); this.#r.register(v, k, v); return v; } drop(v) { return this.#r.unregister(v); } }
const c = new Cache(); const a = c.get("a", (k) => ({ k })); console.log(c.get("a", () => null) === a, c.drop(a), c.drop(a));
}
