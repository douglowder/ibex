// Objects that get their properties one after the other.
const show = (o) => JSON.stringify(o) + ' ' + Object.keys(o).join();
function a(i) { const o = {}; o.x = i; o.y = i + 1; o.z = o.x + o.y; return o; }
function b(i) { const o = { a: i }; if (i & 1) o.b = 2; o.c = 3; return o; }
function c(i) { const o = { x: 0, y: 1 }; o.y = i ? 'yes' : 'no'; o.x = o.y + '!'; o.w = [o.x, o.y]; return o; }
function d(i) { const o = {}; for (let k = 0; k < i; k++) { o.n = (o.n ?? 0) + k; o.last = k; } o.done = true; return o; }
function e(i) { const o = {}; o.self = o; o.i = i; return o.self === o && o.self.self.i; }
function f(i) { const o = {}, p = {}; o.p = p; p.o = i; p.q = 1; o.r = 2; p.s = o.r + p.q; return [show(o), show(p), o.p === p]; }
function g(i) { const o = {}; const get = () => o.v; o.v = i; const first = get(); o.v = i + 1; return [first, get(), show(o)]; }
function h(i) { const log = []; const say = (x) => { log.push(x); return x; }; const o = {}; o.a = say(i); o.b = say(i + 1); o.a = say(i + 2); return show(o) + log; }
function k(i) { let o; try { o = {}; o.a = 1; o.b = bad(i); o.c = 3; } catch (e) { return show(o) + e.message; } return show(o); }
function bad(i) { if (i & 1) throw new Error('odd ' + i); return i; }
function l(i) { const o = {}; try { o.a = bad(i); } catch (e) { o.e = e.message; } o.z = 1; return show(o); }
function m(i) { const o = {}; o.toString = () => 'mine'; o.valueOf = () => i; return `${o}` + (+o + 1); }
function n(i) { const o = { a: 1 }; o['b'] = 2; o['0'] = 'zero'; o.a++; o.c = o.a; delete o.a; o.a = 'back'; return show(o); }
function q(i) { const list = []; for (let j = 0; j < 3; j++) { const o = {}; o.j = j; if (j === i) continue; o.sq = j * j; list.push(o); } return list.map(show).join(); }
function r(i) { const o = {}; switch (i % 3) { case 0: o.zero = 1; break; case 1: o.one = 1; default: o.other = 1; } o.end = i; return show(o); }
function s(i) { const o = {}; o.a = i > 1 ? { b: 1 } : null; o.c = o.a?.b ?? 'none'; o.d = o.a === null || o.c; return show(o); }
function t(i) { let o = {}; o.a = 1; const first = o; o = {}; o.b = 2; return show(first) + show(o); }
function u(i) { const o = {}; o.x = 1; const p = o; p.y = 2; o.z = p.y; return show(p) + (p === o); }
function v(i) { const o = {}; if (i) { o.a = 1; return show(o); } o.b = 2; return show(o); }
function w(i) { const o = {}; while (i-- > 0) { const p = {}; p.up = o.last; o.last = i; p.i = i; if (i === 1) return show(p) + show(o); } return show(o); }
for (const fn of [a, b, c, d, e, f, g, h, k, l, m, n, q, r, s, t, u, v, w]) for (let i = 0; i < 5; i++) { const x = fn(i); console.log(fn.name, i, typeof x === 'object' && !Array.isArray(x) ? show(x) : x); }
// Late ones, on instances, functions, frozen things, errors, and under a setter.
class Node1 { constructor(v) { this.v = v; } mark() { this.marked = true; return this; } get twice() { return (this.memo ??= this.v * 2); } touch() { this.hits = (this.hits ?? 0) + 1; return this.hits; } }
for (let i = 0; i < 4; i++) { const x = new Node1(i); if (i & 1) x.mark(); x.twice; x.touch(); x.touch(); console.log(show(x), x); }
class Setter { set late(v) { this._late = v; } get late() { return this._late; } } class Plain { } class Under extends Setter { }
function put(o, v) { o.late = v; return o; } console.log([new Setter(), new Plain(), {}, new Under(), { late: 1 }, new Plain(), new Setter(), {}].map((o, i) => { put(o, i); return show(o) + o.late; }));
function grow(o, v) { try { o.extra = v; } catch (e) { return e.message; } return o.extra; } const froz = Object.freeze({ a: 1 }); console.log([{ a: 1 }, froz, { a: 2 }, froz, { a: 3 }, [1], () => 1, new Error('x'), new Map(), 5, 'text'].map((o, i) => grow(o, i)));
try { grow2(null); } catch (e) { console.log(e.message); } function grow2(o) { o.deep = 1; return o; } console.log(grow2({}), grow2(new Plain()), grow2({ z: 1 }), grow2(new Plain()));
const mixed = [1, { q: 1 }, 'a', { q: 2 }, true]; for (const o of mixed) { try { o.late2 = 7; console.log(o.late2); } catch (e) { console.log(e.name); } }
const ns = {}; ns.add = (x, y) => x + y; ns.twice = (x) => ns.add(x, x); ns.name = 'ns'; ns.count = 0; ns.count++; console.log(ns.twice(4), ns, Object.keys(ns)); const cfg = { a: 1 }; cfg.b = ns.add(1, 1); cfg.c = cfg.b + 1; console.log(cfg);
const big = {}; big.a1 = 1; big.a2 = 2; big.a3 = 3; big.a4 = 4; big.a5 = 5; big.a6 = 6; big.a7 = 7; big.a8 = 8; big.a9 = 9; big.a10 = 10; big.a11 = 11; big.a12 = '12'; console.log(big, big.a11 + big.a12);
