// Getters and setters given to objects that exist already.
const log = (...a) => console.log(...a);
const dp = Object.defineProperty, name = 'yy'; const p = { yy: 2 }; const f = (q) => { const one = q.yy; dp(q, name, { get() { return one + 1; } }); return [one, q.yy, q.yy]; }; log(f(p));
const how = { get() { return this.n * 2; }, enumerable: true }; const many = [1, 2, 3].map((n) => Object.defineProperty({ n }, 'dbl', how)); log(many.map((m) => m.dbl), many, JSON.stringify(many));
class K { constructor() { Object.defineProperty(this, 'id', { get: () => 7 }); this.z = this.id; } } const k = new K(); log(k.id, k.z, k); try { k.id = 4; } catch (e) { log(e.message); }
const cache = (obj, key, make) => { Object.defineProperty(obj, 'cached', { configurable: true, get() { const v = make(); Object.defineProperty(obj, 'cached', { value: v }); return v; } }); return obj; }; let made = 0; const c = cache({}, 'cached', () => { made++; return { big: true }; }); log(made, c.cached.big, c.cached === c.cached, made);
let total = 0; const acc = { n: 0, get v() { return this.n; }, set v(x) { this.n = x + 1; } }; for (let i = 0; i < 1000; i++) { acc.v = acc.v + 1; total += acc.v; } log(total, acc.v);
const mixed = (i) => i % 3 === 0 ? { get v() { return i; } } : i % 3 === 1 ? { v: 'text' + i } : { w: i }; let s = ''; for (let i = 0; i < 12; i++) s += mixed(i).v + ','; log(s);
