// Symbols: as values, as names of properties, and where the language wants something else.
{
  const s = Symbol("a b"), u = Symbol(), t = Symbol("");
  console.log({ [s]: 1, x: 2, [u]: 3, [t]: 4 });
  class A { get [Symbol.toStringTag]() { return "Tagged"; } x = 1; }
  console.log(new A(), `${new A()}`);
  console.log({ [Symbol.toStringTag]: "T", y: 1 }, String({ [Symbol.toStringTag]: "T" }));
  console.log([s, u, t, Symbol.iterator, Symbol.for("k")]);
  console.log(s, u, t);
  console.log("%s", "x");
  for (const f of [() => s + "", () => `${s}`, () => s + 1, () => +s, () => s * 2, () => s < 1, () => [s].join(), () => s.x.y, () => { s.x = 1; }, () => s(), () => new Symbol(), () => Symbol.keyFor("x"), () => [...s], () => { for (const x of s) ; }, () => ({})[s].y, () => ({})[s](), () => Number(s), () => { "use strict"; Object.freeze({ [s]: 1 })[s] = 2; }, () => { Object.freeze({})[s] = 2; }, () => s in 1, () => JSON.stringify({ [s]: s, a: s, b: [s] }), () => Symbol.for(s), () => Symbol(s), () => isNaN(s), () => Math.abs(s), () => parseInt(s), () => "a".indexOf(s), () => setTimeout(s), () => new Map([s]), () => Object.defineProperty(Object.freeze({}), s, { value: 1 })]) {
    try { console.log(f()); } catch (e) { console.log(e.name + ": " + e.message); }
  }
  console.log(s.toString(), s.description, u.description, t.description, typeof s, s == s, s == 1, s === u, !s, s ? 1 : 2);
  console.log(Symbol.for("a") === Symbol.for("a"), Symbol.keyFor(Symbol.for("a")), Symbol.keyFor(s), Symbol.for(1).description, Symbol.name, Symbol.length, Symbol.for.name);
  const o = { b: 1, [s]: 2, a: 3 };
  console.log(Object.keys(o), JSON.stringify(o), { ...o }, Object.assign({}, o), s in o, delete o[s], s in o, Object.entries(o), o.hasOwnProperty(s));
  const f = { [s]() {}, [u]: () => 1, [t]: function () {}, get [Symbol.for("g")]() { return 1; } };
  console.log(f[s].name, f[u].name + "|", f[t].name, f);
  console.log(new Map([[s, 1]]), new Set([s]), new Map([[s, 1]]).get(s));
  Object.defineProperty(o, s, { value: 5, enumerable: false }); console.log(o, { ...o }, o[s]);
  class C { static [s] = 1; [s] = 2; [u]() { return 3; } }
  console.log(C, new C(), new C()[u](), C[s]);
  const e = new Error("m", { cause: 1 }); e[s] = 1; console.log(Object.keys(e), e[s]);
  console.log(String(s), [String(s)], s.valueOf() === s);
  console.log(new A() + "", [new A()] + "");
}
{
  const s = Symbol("a b"), u = Symbol();
  const T = Symbol.toStringTag;
  class Q0 { get [T]() { return "Q"; } }
  class Q1 { get [T]() { return "R"; } }
  class Q2 { get [T]() { return 1; } }
  class Q3 { get [T]() { return ""; } }
  class Q4 { static get [T]() { return "R"; } }
  class Q5 extends Error { get [T]() { return "R"; } }
  for (const f of [() => [1].map(s), () => new Map(s), () => new Set(s), () => Array.from(s), () => Object.entries(s), () => Object.keys(s), () => ({ ...s }), () => Object.assign({}, s), () => [1].map([s]), () => { const { a } = s; return a; }, () => s.description, () => s.foo, () => s.toString.name, () => s[T], () => "a" in s, () => s instanceof Object, () => s instanceof Symbol,
    () => { throw s; }, () => Promise.resolve(s), () => new Error(s), () => new Error("x", { cause: s }).cause, () => [3, s].sort(), () => [s, s].indexOf(s), () => [s].includes(s), () => Object.is(s, s), () => Object.fromEntries([[s, 1]]), () => Object.hasOwn({ [s]: 1 }, s), () => Object.groupBy([1], () => s), () => Map.groupBy([1], () => s),
    () => Array.isArray(s), () => ({ a: s }), () => String(u), () => u.toString(), () => s.description.length, () => s.length, () => Symbol("x", "y"), () => Symbol(undefined).toString(), () => Symbol(null).toString(), () => Symbol(12).toString(), () => Symbol({ toString() { return "q"; } }).toString(), () => Symbol.for().description, () => Symbol.for(undefined) === Symbol.for("undefined"),
    () => { const o = { [T]: "Z" }; Object.defineProperty(o, T, { enumerable: false }); return o; }, () => ({ [T]: 5 }) + "", () => ({ [T]: "" }) + "", () => { return new Q0(); }, () => { return [new Q1(), new Q1() + ""]; }, () => { return [new Q2(), new Q2() + ""]; }, () => { return [new Q3(), new Q3() + ""]; },
    () => { return Q4; }, () => { return [new Q5("m") + "", String(new Q5("m")).length]; },
    () => { const o = Object.create(null); o[s] = 1; o.b = 2; return o; }, () => { const o = Object.create(null); o[T] = "J"; return o; },
    () => { const a = [1, 2]; a[s] = 3; return a; }, () => { const a = [1, 2]; a[s] = 3; a.x = 1; return [Object.keys(a), { ...a }, JSON.stringify(a)]; }, () => { const m = new Map([[1, 2]]); m[s] = 3; return m; }, () => { const f = () => 1; f[s] = 3; return f; },
    () => Object.getOwnPropertySymbols({ [s]: 1, a: 2, [u]: 3 }), () => typeof Symbol, () => Symbol.iterator.toString(), () => Symbol.keyFor(Symbol.iterator), () => { for (const k in { [s]: 1, a: 1 }) console.log(k); },
    () => s[s], () => { delete s.x; return 1; }, () => delete s.x, () => s ?? 1, () => s || 1, () => s && 1, () => (s, 1), () => void s, () => -s, () => ~s, () => { let x = s; x++; }, () => { let x = s; x += "a"; }, () => s == "a", () => s == { valueOf() { return s; } }, () => s != null, () => s === s,
    () => "abc".replace("b", s), () => "abc".split(s), () => "abc".concat(s), () => "abc"[s], () => [1, 2][s], () => new Set([s, s, u]).size, () => JSON.stringify(s), () => JSON.stringify([s]), () => JSON.stringify({ a: s }, null, 2), () => Number.isInteger(s), () => isFinite(s), () => Math.max(1, s), () => Boolean(s), () => new Uint8Array([s]), () => [s] + "", () => [s, 1].join("-"), () => `${[s]}`, () => parseFloat(s), () => "x".padStart(3, s), () => "x".repeat(s), () => [1].at(s), () => [1][s] = 2, () => /a/.test(s), () => s.valueOf() === s, () => s.toString.call(s)]) {
    try { console.log(f()); } catch (e) { console.log(typeof e == "symbol" ? e : e.name + ": " + e.message); }
  }
}
{
  const s = Symbol("a b"), u = Symbol();
  console.log(Object.getOwnPropertySymbols({ [s]: 1, a: 2, [u]: 3 }));
  const o = { [s]: 1, a: 2 }; console.log(Object.getOwnPropertySymbols(o)); o[u] = 5; console.log(Object.getOwnPropertySymbols(o), o[u]);
  class A { [s] = 1; get [u]() { return 1; } } console.log(Object.getOwnPropertySymbols(new A()), Object.getOwnPropertySymbols([1]), Object.getOwnPropertySymbols("x"), Object.getOwnPropertySymbols(1));
  const w = [1, 2]; w[s] = 3; console.log(Object.getOwnPropertySymbols(w));
  const d = {}; for (let i = 0; i < 90; i++) d["k" + i] = i; d[s] = 5; console.log(Object.getOwnPropertySymbols(d));
}
{
  const T = Symbol.toStringTag, I = Symbol.iterator, A = Symbol.asyncIterator, own = Symbol("own"), F = Symbol.for("f");
  class W { get [T]() { return "W!"; } *[I]() { yield 1; yield 2; } static [own] = 4; [F] = 1; }
  class V extends W { get [T]() { return super[T] + "V"; } }
  const Z = class {}; const all = () => [[1], new Map([[1, 2]]), new Set([1]), { a: 1 }, { [T]: "lit", [I]() { return [7][Symbol.iterator](); } }, "str", 5, new Uint8Array(1), (function* () { yield 1; })(), Promise.resolve(1), () => 1, async () => 1, Z, /a/, new Error("e"), null, undefined, true, Symbol("q"), [1][I](), new Map()[I](), Object.create(null), W, new W(), new V(), { [own]: 1 }, { [F]: "f" }];
  const t = (f) => { try { return f(); } catch (e) { return e.name + ": " + e.message; } };
  for (const x of all()) {
    console.log(t(() => typeof x[I]), t(() => x[T]), t(() => x[A]), t(() => x[own]), t(() => x[F]), t(() => I in x), t(() => T in x), t(() => own in x), t(() => typeof x?.[I]));
    if (x != null && typeof x[I] === "function") console.log(t(() => [...x].length), t(() => x[I]().next().value));
  }
  for (const x of all().filter((x) => x == null || !["Generator", "Array Iterator", "Map Iterator", "AsyncFunction"].includes(x[T]))) { t(() => { x[own] = 9; }); console.log(t(() => x[own]), t(() => Object.getOwnPropertySymbols(x).length), t(() => { x[T] = "set"; return x[T]; })); }
  const pick = (n) => [I, T, own, F, A][n];
  for (const x of all()) console.log([0, 1, 2, 3, 4].map((n) => t(() => typeof x[pick(n)])).join());
  for (const x of [{ toString: () => own }, { toString: () => F }, { valueOf: () => own, toString: () => ({}) }]) console.log(t(() => ({ [own]: 1, [F]: 2, x: 3 })[x]), t(() => { const o = {}; o[x] = 5; return Object.getOwnPropertySymbols(o).length; }), t(() => x in { [own]: 1 }), t(() => `${x}`));
  function toObj(o) { const m = Object.create(null); for (const [k, v] of Object.entries(o)) m[k] = v; for (const k of Object.getOwnPropertySymbols(o)) m[k] = o[k]; return m; }
  console.log(toObj({ a: 1, [own]: 2, b: 3, [F]: 4 })); console.log(toObj(new W())[F], own in toObj({ [own]: undefined }));
  const iterable = (x) => typeof x === "object" && typeof x?.[Symbol.iterator] === "function"; console.log(all().map(iterable).join());
}
{
  const s = Symbol("s"), u = Symbol.for("u"), dyn = Symbol("d" + JSON.parse("1"));
  const o = Object.fromEntries([[s, 1], ["a", 2], [dyn, 3]]); console.log(o[s], o[u], o.a, o[dyn], o);
  const q = Object.fromEntries(new Map([[u, "x"]])); console.log(q[u], q[s], u in q, Object.hasOwn(q, u));
  const g = Object.groupBy([1, 2, 3, 4], (x) => x % 2 ? s : u); console.log(g[s], g[u], g[dyn]);
  const h = Object.groupBy([1, 2, 3, 4], (x) => x > 2 ? "big" : dyn); console.log(h.big, h[dyn], h[s]);
  const kk = { toString: () => s }, k2 = { toString: () => "a" };
  const p = { [s]: 1, a: "t" }; for (const k of [kk, k2]) { console.log(p[k], k in p, Object.hasOwn(p, k)); p[k] = 5.5; console.log(p[s], p.a); delete p[k]; console.log(p[s], p.a, k in p); }
  const d = {}; Object.defineProperty(d, kk, { value: 7, enumerable: true }); console.log(d[s], d); const lit = { [kk]: 8, [k2]: 9 }; console.log(lit[s], lit.a);
  const c = {}; for (const k of [kk, k2]) c[k] = k === kk; console.log(c[s], c.a, Object.keys(c).length);
}
