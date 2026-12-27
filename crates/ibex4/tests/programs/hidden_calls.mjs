// Getters, conversions and iterators change what was read before, without a call to be seen.
{
  const o = { x: 1, get y() { this.x = 2; return 0; } };
  const keys = JSON.parse('["y","z"]');
  function f(o, k) { const a = o.x; const m = o[k]; const b = o.x; return [a, m, b]; }
  console.log(f(o, keys[0]), f({ x: 5, y: 6, z: 7 }, keys[1]));
  class C { x = 1; get y() { this.x++; return 9; } }
  function g(o, k) { const a = o.x; const m = o[k]; return [a, m, o.x]; }
  console.log(g(new C(), keys[0]));
  let n = 0;
  const q = { get w() { n++; return 1; } };
  function h(k) { const a = n; q[k]; return [a, n]; }
  console.log(h(JSON.parse('"w"')));
}
{
  const key = (s) => JSON.parse(JSON.stringify(s));
  const show = (name, f) => { try { console.log(name, f()); } catch (e) { console.log(name, e.name + ": " + e.message); } };
  const mk = () => ({ x: 1, z: 5, get y() { this.x = 2; return 0; } });
  show("rest", () => { const o = mk(); const a = o.x; const { z, ...r } = o; return [a, z, r, o.x]; });
  show("pattern", () => { const o = mk(); const a = o.x; const { [key("y")]: m } = o; return [a, m, o.x]; });
  show("assign", () => { const o = mk(); const a = o.x; let m; ({ [key("y")]: m } = o); return [a, m, o.x]; });
  class P { get v() { this.x = 7; return 1; } static get s() { this.t = 8; return 2; } }
  class Q extends P { x = 1; read() { const a = this.x; const m = super.v; return [a, m, this.x]; } static t = 1; static look() { const a = this.t; const m = super.s; return [a, m, this.t]; } }
  show("super", () => new Q().read());
  show("super static", () => Q.look());
  show("optional", () => { const o = mk(); const a = o.x; const m = o?.[key("y")]; return [a, m, o.x]; });
  show("call", () => { const o = { x: 1, get f() { this.x = 3; return () => 4; } }; const a = o.x; const m = o[key("f")](); return [a, m, o.x]; });
  show("update", () => { const o = { x: 1, q: 1, get f() { this.x = 3; return this.q; }, set f(v) { this.x += v; this.q = v; } }; const a = o.x; o[key("f")]++; return [a, o.x, o.q]; });
  show("logical", () => { const o = { x: 1, get f() { this.x = 3; return 0; }, set f(v) { this.x += v; } }; const a = o.x; o[key("f")] ||= 5; return [a, o.x]; });
  show("typeof", () => { const o = mk(); const a = o.x; const m = typeof o[key("y")]; return [a, m, o.x]; });
  show("in", () => { const o = mk(); const a = o.x; const m = key("y") in o; return [a, m, o.x]; });
  show("loop", () => { const o = mk(); let s = ""; for (const k of key(["x", "y", "z"])) { const a = o.x; const m = o[k]; s += [a, m, o.x] + ";"; } return s; });
  show("array", () => { const a = [1, 2, 3]; const o = { n: 0, get 1() { this.n++; return 5; } }; const i = key(1); const b = o.n; const m = o[i]; return [b, m, o.n, a[i]]; });
  show("template", () => { const o = { x: 1, toString() { this.x = 9; return "t"; } }; const a = o.x; const m = `${o}`; return [a, m, o.x]; });
  show("plus", () => { const o = { x: 1, valueOf() { this.x = 9; return 2; } }; const a = o.x; const m = o + 1; return [a, m, o.x]; });
  show("compare", () => { const o = { x: 1, valueOf() { this.x = 9; return 2; } }; const a = o.x; const m = o < 5; return [a, m, o.x]; });
  show("minus", () => { const o = { x: 1, valueOf() { this.x = 9; return 2; } }; const a = o.x; const m = -o; return [a, m, o.x]; });
  show("tokey", () => { const o = { x: 1, toString() { this.x = 9; return "k"; } }; const a = o.x; const m = { [o]: 1 }; return [a, m, o.x]; });
  show("elemkey", () => { const o = { x: 1, toString() { this.x = 9; return "k"; } }; const t = { k: 4 }; const a = o.x; const m = t[o]; return [a, m, o.x]; });
  show("eq", () => { const o = { x: 1, valueOf() { this.x = 9; return 2; } }; const a = o.x; const m = o == 2; return [a, m, o.x]; });
  show("spread", () => { const o = mk(); const a = o.x; const m = { ...o }; return [a, m, o.x]; });
  show("iter", () => { const o = { x: 1, *[Symbol.iterator]() { this.x = 5; yield 1; this.x = 6; yield 2; } }; const a = o.x; const [p] = o; const b = o.x; const [...r] = o; return [a, p, b, r, o.x]; });
  show("for of", () => { const o = { x: 1, *[Symbol.iterator]() { this.x = 5; yield 1; this.x = 6; yield 2; } }; const a = o.x; let s = ""; for (const p of o) s += p + ":" + o.x + ";"; return [a, s, o.x]; });
  let g = 1;
  const w = { get y() { g = 2; return 0; } };
  show("global", () => { const a = g; const m = w[key("y")]; return [a, m, g]; });
  show("closure", () => { let c = 1; const q = { get y() { c++; return 0; } }; const a = c; const m = q[key("y")]; return [a, m, c]; });
  show("def", () => { let n = 0; const o = { x: 1 }; const t = { get d() { n++; o.x = 4; return undefined; } }; const a = o.x; const { [key("d")]: d = 3 } = t; return [a, d, o.x, n]; });
}
{
  const show = (name, f) => { try { console.log(name, f()); } catch (e) { console.log(name, e.name + ": " + e.message); } };
  const [Y, F, D] = JSON.parse('["y","f","d"]');
  const mk = () => ({ x: 1, z: 5, get y() { this.x = 2; return 0; } });
  show("pattern", () => { const o = mk(); const a = o.x; const { [Y]: m } = o; return [a, m, o.x]; });
  show("assign", () => { const o = mk(); const a = o.x; let m; ({ [Y]: m } = o); return [a, m, o.x]; });
  show("optional", () => { const o = mk(); const a = o.x; const m = o?.[Y]; return [a, m, o.x]; });
  show("call", () => { const o = { x: 1, get f() { this.x = 3; return () => 4; } }; const a = o.x; const m = o[F](); return [a, m, o.x]; });
  show("update", () => { const o = { x: 1, q: 1, get f() { this.x = 3; return this.q; }, set f(v) { this.q = v; } }; const a = o.x; o[F]++; return [a, o.x, o.q]; });
  show("logical", () => { const o = { x: 1, get f() { this.x = 3; return 1; }, set f(v) { this.x += v; } }; const a = o.x; o[F] ||= 5; return [a, o.x]; });
  show("typeof", () => { const o = mk(); const a = o.x; const m = typeof o[Y]; return [a, m, o.x]; });
  let g = 1;
  const w = { get y() { g = 2; return 0; } };
  show("global", () => { const a = g; const m = w[Y]; return [a, m, g]; });
  show("closure", () => { let c = 1; const q = { get y() { c++; return 0; } }; const a = c; const m = q[Y]; return [a, m, c]; });
  show("def", () => { let n = 0; const o = { x: 1 }; const t = { get d() { n++; o.x = 4; return undefined; } }; const a = o.x; const { [D]: d = 3 } = t; return [a, d, o.x, n]; });
  let p = 0, q = 0, r = 0;
  function* three() { p = 10; yield 1; p = 20; yield 2; p = 30; yield 3; }
  show("take", () => { [p, q, r] = three(); return [p, q, r]; });
  show("take 2", () => { let s = 0, t = 0; function* two() { yield 1; s = 9; yield 2; t = 9; } [s, t] = two(); return [s, t]; });
  show("take rest", () => { let s = 0, t = 0; function* two() { yield 1; s = 9; yield 2; } [s, ...t] = two(); return [s, t]; });
  show("take prop", () => { const o = { a: 0, b: 0 }; function* two() { yield 1; o.a = 9; yield 2; } [o.a, o.b] = two(); return [o.a, o.b]; });
  show("close", () => { let s = 0; function* two() { try { yield 1; yield 2; } finally { s = 7; } } [s] = two(); return s; });
  show("close 2", () => { const o = { a: 0 }; const it = { [Symbol.iterator]() { return { next() { return { value: 5, done: false }; }, return() { o.a = 8; return {}; } }; } }; [o.a] = it; return o.a; });
  show("plus eq", () => { const o = { x: 1, valueOf() { this.x = 9; return 2; } }; let s = 1; const a = o.x; s += o; return [a, s, o.x]; });
  show("minus eq", () => { const o = { x: 1, valueOf() { this.x = 9; return 2; } }; let s = 1; const a = o.x; s -= o; return [a, s, o.x]; });
  show("inc", () => { const o = { x: 1, valueOf() { t.y = 9; return 2; } }; const t = { y: 1, o }; const a = t.y; let k = o; k++; return [a, k, t.y]; });
  show("bitnot", () => { const o = { x: 1, valueOf() { this.x = 9; return 2; } }; const a = o.x; const m = ~o; return [a, m, o.x]; });
  show("unary plus", () => { const o = { x: 1, valueOf() { this.x = 9; return 2; } }; const a = o.x; const m = +o; return [a, m, o.x]; });
  show("in", () => { const o = { x: 1, toString() { this.x = 9; return "k"; } }; const a = o.x; const m = o in { k: 1 }; return [a, m, o.x]; });
  show("prop eq", () => { const o = { x: 1, valueOf() { this.x = 9; return 2; } }; const t = { s: 1 }; const a = o.x; t.s += o; return [a, t.s, o.x]; });
  show("setter key", () => { const o = { x: 1, toString() { this.x = 9; return "k"; } }; const t = {}; const a = o.x; t[o] = 5; return [a, t, o.x]; });
  show("del key", () => { const o = { x: 1, toString() { this.x = 9; return "k"; } }; const t = { k: 1, l: 2 }; const a = o.x; delete t[o]; return [a, t, o.x]; });
  show("tag", () => { class T { x = 1; get [Symbol.toStringTag]() { this.x = 5; return "Z"; } } const t = new T(); const a = t.x; const m = `${t}`; return [a, m, t.x]; });
  show("symbol getter", () => { const S = Symbol("s"); const o = { x: 1, get [S]() { this.x = 5; return 2; } }; const a = o.x; const m = o[S]; return [a, m, o.x]; });
}
