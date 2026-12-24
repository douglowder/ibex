// Objects and functions that change after they are made, among others that do not.
const o1 = { a: 1 }, o2 = { c: 1 }; if (Math.random() < 2) o1.b = 2;
console.log([o1, o2].map((x) => x.a), [o2, o1].map((x) => x.c), [o1, o2].map((x) => x.b));
class P { constructor(n) { this.n = n; } } class Q { constructor(m) { this.m = m; } }
const p = new P(1), q = new Q(2); q.late = 5; const all = [p, q, new P(3)]; for (const x of all) console.log(x.n, x.m, x.late);
function pick(k) { const r = { id: k }; if (k > 1) r.more = k * 2; return r; } const other = { name: 'x' };
console.log([pick(1), pick(2), other, pick(3)].map((x) => x.id), [pick(1), pick(2), other].map((x) => x.more));
class A1 { constructor(x) { this.x = x; } area() { return this.x; } } class B1 { constructor(y) { this.y = y; } area() { return -this.y; } }
function side(o) { return o.kind === 1 ? o.x : o.y; }
const kinds = [Object.freeze({ kind: 1, x: 5 }), { y: 2, kind: 2 }, structuredClone({ kind: 1, x: 7, z: 1 }), Object.freeze({ kind: 2, y: 9, w: 0 })];
console.log(kinds.map(side), kinds.map((o) => o.x), kinds.map((o) => 'x' in o));
const four = [Object.freeze(new A1(1)), new B1(2), new A1(3), Object.freeze(new B1(4))];
console.log(four.map((o) => o.area()), four.map((o) => o instanceof A1), four.map((o) => o.x), four.map((o) => o.y));
const t1 = Object.freeze({ a: 1, b: 2 }), u = { b: 3, a: 4 }; for (const o of [t1, u]) { const { a, ...r } = o; console.log(a, r, { ...o, c: 1 }, Object.keys(o)); }
const copy = structuredClone({ p: { q: 1 }, r: [1, 2] }); console.log(copy.p.q, copy.r[1], copy, [copy, { r: 1 }].map((o) => o.p));
const f = (x) => x + 1, g = (x) => x * 2, h = function (x) { return x - 1; }; f.tag = 'f';
console.log([f, g].map((k) => k(3)), [g, f, h].map((k) => k(5)), [f, g, h].map((k) => k.tag));
const made = [1, 2, 3].map((n) => { const k = (x) => x * n; if (n > 1) k.n = n; return k; }); made.push(g); console.log(made.map((k) => k(10)), made.map((k) => k.n));
function run(k, x) { return typeof k === 'function' ? k(x) : k; } console.log(run(f, 1), run(5, 1), run(h, 1), run(made[2], 1), run(Math.abs, -3));
class K { constructor() { this.k = 1; } m() { return 7; } static s(x) { return x + 100; } } K.extra = 1;
const mix = [f, Math.sqrt, K.s, new K().m, made[1], (...a) => a.length]; mix[5].own = 1; console.log(mix.map((k) => k(16)));
for (const k of [f, K, {}, new K(), null, 3]) { try { console.log(typeof k, k(1)); } catch (e) { console.log(e.name, e.message); } }
const one = { go(x) { return x + this.d; }, d: 5 }; one.go.note = 'n'; const two = { go: f, d: 1 }; console.log([one, two].map((x) => x.go(1)), one.go.note);
