// `for await` over everything else, and how it compares with other things that run.
const out = [];
const log = (...a) => { out.push(a.join(" ")); };
const flush = (title) => { console.log(title + ": " + out.join(", ")); out.length = 0; };
const ticks = async (name, n) => { for (let i = 0; i < n; i++) { log(name + i); await null; } };
{ const t = ticks("t", 14); for await (const x of [1, Promise.resolve(2), new Promise((r) => setTimeout(r, 1, 3))]) log("got" + x); log("over"); await t; flush("an array"); }
{ const t = ticks("t", 8); for await (const x of ["a", "b"]) { log(x); break; } log("after"); await t; flush("leaving an array"); }
{ for await (const [k, v] of new Map([["a", 1], ["b", 2]])) log(k + v); for await (const x of new Set([1.5, 2.5])) log(x); for await (const c of "hé𝒳") log(c); for await (const b of new Uint8Array([7, 8])) log(b); for await (const x of [5, 6].values()) log(x); flush("collections"); }
function* sync(n) { try { for (let i = 0; i < n; i++) yield i === 2 ? Promise.resolve("two") : i; return "r"; } finally { log("closed"); } }
{ const t = ticks("t", 20); for await (const x of sync(4)) log("got" + x); await t; flush("a generator"); }
{ const t = ticks("t", 10); for await (const x of sync(4)) { log("got" + x); if (x === 1) break; } log("after"); await t; flush("leaving a generator"); }
{ const t = ticks("t", 10); try { for await (const x of sync(4)) { log("got" + x); throw new Error("mine"); } } catch (e) { log(e.message); } await t; flush("throwing"); }
function* rejects() { try { yield 1; yield Promise.reject(new Error("no")); yield 3; } finally { log("closed"); } }
{ const t = ticks("t", 10); try { for await (const x of rejects()) log("got" + x); } catch (e) { log(e.message); } await t; flush("a promise that fails"); }
class Range {
  constructor(a, b, step = 1) { this.a = a; this.b = b; this.step = step; }
  [Symbol.asyncIterator]() {
    let at = this.a; const { b, step } = this; log("ask");
    return { next: async () => { log("next"); const value = at; at += step; return { value, done: value >= b }; }, return: async (x) => { log("return " + x); return { value: x, done: true }; } };
  }
}
{ const t = ticks("t", 12); for await (const x of new Range(0, 3)) log("got" + x); await t; flush("a class of its own"); }
{ const t = ticks("t", 12); for await (const x of new Range(0, 30, 10)) { log("got" + x); if (x) break; } await t; flush("leaving it"); }
const once = { [Symbol.asyncIterator]() { let n = 0; return { next() { return n++ ? { done: true } : { value: Promise.resolve(1), done: false }; } }; } };
{ const t = ticks("t", 5); for await (const x of once) log(x instanceof Promise ? "a promise" : x); await t; flush("values aren't waited for"); }
{ for await (const x of once) break; for await (const x of once) { log("in"); break; } flush("without a way to say so"); }
const both = { [Symbol.iterator]() { let n = 0; return { next: () => ({ value: n, done: n++ > 2 }), return() { log("told"); return {}; } }; } };
{ const t = ticks("t", 14); for await (const x of both) log("got" + x); for await (const x of both) break; await t; flush("a plain iterable of its own"); }
const wrong = {
  number: () => 5, null: () => null, undefined: () => undefined, object: () => ({ a: 1 }), function: () => () => 1,
  method: () => ({ [Symbol.asyncIterator]: () => 5 }), next: () => ({ [Symbol.asyncIterator]: () => ({}) }), result: () => ({ [Symbol.asyncIterator]: () => ({ next: () => 5 }) }),
  nothing: () => ({ [Symbol.asyncIterator]: () => ({ next: async () => undefined }) }), throws: () => ({ [Symbol.asyncIterator]: () => ({ next() { throw new Error("next"); } }) }),
  back: () => ({ [Symbol.asyncIterator]: () => ({ next: () => ({ value: 1 }), return: () => 1 }) }), fails: () => ({ [Symbol.asyncIterator]: () => ({ next: () => ({ value: 1 }), return: async () => { throw new Error("return"); } }) }),
};
for (const k in wrong) { const v = wrong[k](); try { for await (const x of v) { log("x" + x); break; } log("fine"); } catch (e) { log(e.name + " " + e.message); } try { for await (const x of v) throw new Error("mine"); } catch (e) { log(e.message); } flush(k); }
async function* g() { yield 1; yield 2; }
const mixed = [g(), [3, 4], new Set([5])];
for (const m of mixed) for await (const x of m) log(x); flush("different things");
{ const it = g(); log(it[Symbol.asyncIterator]() === it); log(typeof it[Symbol.asyncIterator], typeof it.next, it[Symbol.iterator], it[Symbol.toStringTag]); flush("itself"); }
console.log(g, g(), String(g()), Object.prototype.toString.call(g), g.name, g.length, typeof g(), g() instanceof Object, { g: g() }); console.log([g()], JSON.stringify(g()), Object.keys(g()).length, "next" in g(), g().foo);
try { new g(); } catch (e) { console.log(e.name, e.message); }
try { await g().next.call(5); } catch (e) { console.log(e.name, e.message); }
