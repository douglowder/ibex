// Properties read under one of a few names.
const T = { a: ["x"], b: ["y", "z"], c: [] };
const nodes = [{ t: "a", x: { v: 1 } }, { t: "b", y: { v: 2 }, z: { v: 3 } }, { t: "c", w: 5 }, { t: "b", y: { v: 4 }, z: undefined }];
let out = []; for (const n of nodes) for (const k of T[n.t]) { const c = n[k]; out.push(k, c === undefined ? "none" : c.v); } console.log(out.join());
const H = { a(n) { return "A" + n.x.v; }, b: (n) => "B" + n.y.v, c() { return this === H; } }; console.log(nodes.map((n) => H[n.t](n)));
function get(o, k) { return o[k]; }
const p = { one: 1, two: 2, three: 3 }; for (const k of ["one", "two", "three", "four"]) console.log(k, get(p, k)); p.four = 4; console.log(get(p, "four")); delete p.one; console.log(get(p, "one"), get(p, "two"));
const mixed = { n: 1, s: "str", f: 1.5, o: { q: 1 }, u: undefined, z: null, b: true }; for (const k of ["n", "s", "f", "o", "u", "z", "b"]) console.log(k, mixed[k], typeof mixed[k]);
let i = 0; const seen = []; for (const k of ["n", "f", "n", "f"]) { mixed[k] = i++; mixed.n += 10; seen.push(mixed[k], mixed.n, mixed.f); } console.log(seen.join());
class P { constructor() { this.x = 1; this.y = 2; } get z() { return this.x + this.y; } m() { return "m" + this.x; } } class Q extends P { constructor() { super(); this.w = 9; } m() { return "q" + super.m(); } }
for (const o of [new P(), new Q()]) { for (const k of ["x", "y", "z", "w", "none"]) console.log(k, o[k]); for (const k of ["m"]) console.log(o[k]()); }
const F = { add: (a, b) => a + b, sub: (a, b) => a - b, neg: (a) => -a }; for (const op of ["add", "neg", "sub", "add"]) console.log(F[op](7, 2)); F.neg = (a) => "changed" + a; for (const op of ["add", "neg"]) console.log(F[op](1, 2));
try { for (const k of ["x", "y"]) { let q = k === "y" ? null : { x: 1, y: 2 }; console.log(q[k]); } } catch (e) { console.log(e instanceof TypeError); }
const ks = ["toString", "x"]; for (const k of ks) console.log(typeof ({ x: 1 })[k]);
const arr = [[1], { length: 1 }, "s", null, undefined, 5, new Uint8Array(1), [], new Map(), [0.5], [null, 1], () => 1]; console.log(arr.map((x) => Array.isArray(x)).join());
function flat(x, out) { if (Array.isArray(x)) for (const y of x) flat(y, out); else out.push(x); return out; } console.log(flat([1, [2, [3, "4"], []], { a: [5] }], []));
const cnt = { hits: 0, misses: 0 }; for (let j = 0; j < 100; j++) { const k = j % 3 ? "hits" : "misses"; cnt[k] = cnt[k] + 1; } console.log(cnt);
const J = JSON.parse('{"hits": 3, "other": {"hits": 4}}'); for (const k of ["hits", "misses", "other"]) console.log(k, J[k]);
const dict = {}; for (const w of ["b", "a", "b", "c", "b"]) dict[w] = (dict[w] || 0) + 1; for (const k of ["a", "b", "c", "d"]) console.log(k, dict[k]);
