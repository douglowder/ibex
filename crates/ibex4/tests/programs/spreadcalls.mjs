// Calls with spread arguments.
const log = (...a) => console.log(a.length, a);
function two(a, b) { return [a, b]; }
function def(a = 1, b = 2, ...c) { return [a, b, c]; }
class Obj { constructor(k) { this.k = k; } m(a, b, ...r) { return [this.k, a, b, r]; } }
const xs = [1, 2, 3, 4], ss = ["a", "b"], es = [], hs = [1, , 3], fs = [0.5, 1.5], mix = [1, "x", null, undefined, { q: 1 }];
for (const l of [xs, es, fs]) { log(...l); console.log(two(...l), two(0, ...l), two(7, 8, ...l), def(...l), def(9, ...l), def(9, 8, 7, ...l)); }
log(...ss); log(...hs); console.log(two(...hs), def(...hs), def(5, 6, ...hs), def(undefined, ...hs)); log(...mix); console.log(def(...mix));
const o = new Obj("k"); console.log(o.m(...xs), o.m(...es), o.m("z", ...ss), o.m("z", "y", "x", ...ss));
log(...xs, ...ss); log(...xs, 5); log(0, ...ss, 1, ...es, 2); log(..."héy"); log(...new Set([3, 3, 4])); log(...new Map([[1, 2]]));
function* g() { yield 1; yield "two"; } log(...g()); console.log(two(...g()), two(0, ...g()));
console.log(Math.max(...xs), Math.min(...fs), Math.max(...es), Math.max(3, ...xs, 9), String.fromCharCode(...[72, 105]));
const t = []; t.push(...xs); t.push(...ss, ...es); t.unshift(...fs); console.log(t, t.push(...[]));
const fns = [(a) => a, (a, b) => b, (...r) => r.length, two, (a, b, c, d) => d, Math.max, () => "none"]; for (const f of fns) console.log(f(...xs), f(...[5]), f(1, ...xs));
let count = 0; const add = (...n) => { for (const x of n) count += x; return add; }; add(...xs)(...xs, 5)(...es); console.log(count);
console.log(two.apply(null, xs), two.apply(null, null), two.apply(undefined), o.m.apply({ k: "other" }, xs), Math.max.apply(null, xs), def.apply(null, [undefined, 3]));
console.log(o.m.apply(o, ["p"]), two.apply(null, new Uint8Array([7, 8])));
// The callee may change the array it was called with.
const live = [1, 2, 3]; function change(a, ...r) { live.length = 0; live.push(9); return [a, r, live.length]; } console.log(change(...live), live);
function keep(...r) { return r; } const k1 = [1, 2]; const k2 = keep(...k1); k2.push(3); console.log(k1, k2, keep(...k1) === k1);
try { two(...undefined); } catch (e) { console.log(e instanceof TypeError); }
try { let n = null; two(...n); } catch (e) { console.log(e instanceof TypeError); }
try { two(...5); } catch (e) { console.log(e instanceof TypeError); }
function many(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s) { return [a, p, q, r, s]; } console.log(many(...Array.from({ length: 19 }, (_, i) => i)), many(1, ...xs));
const big = Array.from({ length: 200 }, (_, i) => i * 3 % 101); console.log(Math.max(...big), keep(...big).length, two(...big), def(...big)[2].length);
class Em { constructor() { this.m = new Map(); } on(e, f) { let l = this.m.get(e); if (!l) this.m.set(e, l = []); l.push(f); return this; } emit(e, ...a) { const l = this.m.get(e); if (l) for (const f of l) f(...a); return !!l; } }
const em = new Em(); let s = 0, tt = ""; em.on("a", (x, y) => { s += x + y; }).on("a", (x) => { s ^= x; }).on("b", () => { s++; }).on("s", (x, ...r) => { tt += x + r.join("-") + ";"; });
for (let i = 0; i < 100; i++) em.emit(i & 3 ? "a" : "b", i, 1); em.emit("s", "x", 1, 2); em.emit("s", "y"); console.log(s, tt, em.emit("none", 1), em.emit("s"));
console.log(tt); const opt = { f: null, g: (...r) => r.length }; console.log(opt.f?.(...xs), opt.g?.(...xs), opt.h?.(...xs));
