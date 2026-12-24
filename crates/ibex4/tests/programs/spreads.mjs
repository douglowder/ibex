// Copying properties with spreads and rest patterns, and the order in which objects list their properties.

let st = { a: 1, b: 2, c: 3, d: { x: 1, y: 2 }, e: [1, 2, 3] };
for (let i = 0; i < 50; i++) st = { ...st, a: st.a + 1, d: { ...st.d, x: i & 7 } };
console.log(st);
const { a, ...rest } = st; console.log(a, rest);
const { b, d: { x, ...dr }, ...others } = st; console.log(b, x, dr, others);
const o = { p: 1, q: "two" };
const later = { ...o, r: (o.p = 9), p2: o.p }; console.log(later, o);
console.log({ z: 0, ...o, q: "three", z2: 1 }, { ...o, ...{ q: 5, s: 6 } }, { q: 1, ...o, q: 2 });
function mk(n) { return n % 2 ? { k: n, v: "odd" } : { k: n, v: "even", w: null }; }
for (let i = 0; i < 4; i++) console.log({ ...mk(i), i }, Object.keys({ ...mk(i), i }));
function opts(o) { const { size = 3, color = "red", ...more } = { size: 1, ...o }; return [size, color, more]; }
console.log(opts({}), opts({ color: "blue" }), opts({ size: undefined, extra: 1 }), opts(null), opts(undefined));
class C { constructor() { this.m = 1; this.n = 2; } get g() { return 3; } }
const c = { ...new C(), n: 7 }; console.log(c, c.g, c instanceof C);
const cond = [1, 2, 3].map((i) => ({ ...o, i: i > 1 ? { deep: i } : null, t: i > 2 ? "big" : "small" })); console.log(cond);
const e = { ...o }; e.fresh = 1; delete e.p; console.log(e, { ...e });
const fns = { ...o, f() { return this.p; }, g: () => 1 }; console.log(fns.f(), fns.g(), Object.keys(fns));
let sum = 0; const list = [{ t: 1 }, { u: 2 }, { t: 3, u: 4 }, {}]; for (const y of list) sum += (y.t ?? 10) + (y.u ?? 100); console.log(sum);
function opt(o, ...r) { const { p = {}, q = 3 } = o ?? {}; return (p?.v ?? q) + r.length; }
const I = [{ p: { v: 1 } }, null, { q: 9 }, { p: {} }]; let s = 0; for (let i = 0; i < 1000; i++) { try { s += opt(I[i & 3], i); } catch { s--; } } console.log(s);
let n = 0; let cur = { count: 0, step: 1 }; while (cur.count < 100) { cur = { ...cur, count: cur.count + cur.step }; n++; } console.log(cur, n);
const swap = (v) => ({ ...v, a: v.b, b: v.a }); let w = { a: 1, b: "x" }; w = swap(swap(swap(w))); console.log(w);
try { console.log({ ...o, bad: null.x }); } catch (e) { console.log(e instanceof TypeError); }
console.log([{ a: 1, b: 2 }, { b: 1, a: 2 }].map((s) => Object.keys({ ...s, c: 0 }).join()));

// ----- the order of a class's properties -----
class P { constructor() { this.init(); this.b = 1; } init() { this.a = 2; } }
console.log(Object.keys(new P()), JSON.stringify(new P()));
class Q { constructor(x) { if (x) this.a = 1; this.b = 2; } }
console.log(Object.keys(new Q(true)), Object.keys(new Q(false)), new Q(1));
class Base { constructor() { this.id = 1; this.setup(); } setup() {} }
class R extends Base { constructor() { super(); this.z = 3; } setup() { this.early = 1; } read() { return this.late; } }
const r = new R(); r.late = 5; console.log(Object.keys(r), r.read());
class F { x = 1; constructor() { this.y = 2; this.x = 3; } z = 4; }
console.log(Object.keys(new F()));
const mixed = { q: 1, ...new P(), b: 7, c: 8 }; console.log(mixed, Object.keys(mixed));
class T { constructor(n) { for (let i = 0; i < n; i++) this["k" + i] = i; this.end = 1; } }
console.log(Object.keys(new T(2)));
class U { constructor(x) { if (x) { this.a = 1; this.b = 1; } else { this.b = 2; this.a = 2; } } }
console.log(Object.keys(new U(true)), Object.keys(new U(false)));
class V { constructor(x) { if (x) this.a = 1; this.b = 2; } }
class W extends V { constructor(x) { super(x); this.c = 3; } }
const vs = [new W(1), new W(0)]; let all = 0; for (const v of vs) all += (v.a ?? 0) + v.b + v.c; console.log(all, { list: vs });
class X { constructor(x) { this.p = this.q = x; if (x > 1) { this.n++; } this.r = 0; } }
for (const x of [new X(1), new X(2)]) { const k = []; for (const n in x) k.push(n); console.log(k, { ...x }); }
