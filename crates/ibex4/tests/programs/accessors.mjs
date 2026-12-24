// Getters and setters of objects themselves.
const log = (...a) => console.log(...a);
const circle = { r: 2, get area() { return this.r * this.r * 3; }, get double() { return this.area * 2; }, set size(v) { this.r = v / 2; }, get size() { return this.r * 2; } };
log(circle.area, circle.double, circle.size); circle.size = 10; log(circle.r, circle.area, circle.size, circle);
circle.r += 1; circle.size += 2; circle.size++; log(circle.r, circle.size);
const make = (n) => ({ n, get next() { return n + 1; }, get self() { return this; }, m() { return this.next; } });
let sum = 0; for (let i = 0; i < 100; i++) sum += make(i).next + make(i).self.n + make(i).m(); log(sum);
// Listed, copied, written as JSON
let calls = 0; const seen = { a: 1, get b() { calls++; return this.a + calls; }, c: 'x', set d(v) { calls += v; } };
log(Object.keys(seen), Object.values(seen), Object.entries(seen), calls); log(JSON.stringify(seen), calls); const copy = { ...seen, e: 1 }; log(copy, calls); seen.a = 100; log(copy.b, seen.b); copy.b = 5; copy.d = 6; log(copy);
const { a, b, ...others } = seen; log(a, b, others); for (const k in seen) log(k); for (const [k, v] of Object.entries(seen)) log(k, v);
log(Object.entries(seen).map(([k, v]) => k + v).join(), 'b' in seen, Object.hasOwn(seen, 'b'), Object.hasOwn(seen, 'zz'), Object.assign({}, seen)); seen.d = 1000; log(calls);
// One name, an accessor here and a value there
const things = [{ x: 1 }, { get x() { return 2.5; } }, { get x() { return 'three'; }, set x(v) { this.got = v; } }, { y: 0 }, { x: undefined }]; for (const t of things) log(t.x, typeof t.x, t.x === undefined);
things[2].x = 'new'; log(things[2].got, things[2].x); for (const i of [0, 3, 4]) { things[i].x = i; } log(things.map((t) => t.x));
try { things[1].x = 3; } catch (e) { log(e.name + ': ' + e.message); } try { const o = { get only() { return 1; } }; o.only = 2; } catch (e) { log(e.name + ': ' + e.message); }
const w = { set only(v) { this.v = v; } }; log(w.only, (w.only = 4), w.v, w);
// Replaced, deleted, both ways round
const r1 = { get p() { return 'getter'; }, p: 'value' }, r2 = { p: 'value', get p() { return 'getter'; } }, r3 = { get p() { return 'getter'; }, ...{ p: 'spread' } }, r4 = { get p() { return 1; }, set p(v) {}, q: 2 }; log(r1.p, r2.p, r3.p, r4.p, r1, r2, r3, r4); r1.p = 'changed'; r3.p = 'changed too'; r4.p = 7; log(r1.p, r3.p, r4.p);
delete r2.p; log(r2.p, 'p' in r2, Object.keys(r2)); r2.p = 'plain now'; log(r2.p, r2);
// Getters that change the object, throw, or run while something goes over it
const trick = { get a() { delete this.b; this.c = 'late'; return 'A'; }, b: 'B', z: 'Z' }; log(Object.entries(trick), trick); const trick2 = { get a() { delete this.b; return 'A'; }, b: 'B', z: 'Z' }; log({ ...trick2 }, Object.values({ get a() { delete this.b; return 1; }, b: 2 }));
const bad = { get x() { throw new RangeError('no'); }, y: 1 }; for (const f of [() => bad.x, () => JSON.stringify(bad), () => ({ ...bad }), () => Object.values(bad), () => { const { x } = bad; return x; }]) try { log(f()); } catch (e) { log(e.name, e.message); }
// Names known only at run time, stores that reach setters
const key = (i) => 'abcxyz'.charAt(i), state = { get a() { return 'ga'; }, set b(v) { this.log.push(v); }, log: [], c: 1 }; for (let i = 0; i < 6; i++) { log(key(i), state[key(i)]); } for (const i of [1, 2, 3]) state[key(i)] = i * 10; log(state.log, state); Object.assign(state, { b: 'via assign' }); const more = {}; for (const i of [1, 4]) more[key(i)] = 'more' + i; Object.assign(state, more); log(state.log, state);
class Temp { #c = 0; set f(v) { this.#c = (v - 32) / 1.8; } get f() { return this.#c * 1.8 + 32; } get c() { return this.#c; } } const tt = new Temp(); for (const k of [key(5), 'f']) tt[k + ''] = 212; log(tt.c, tt.f); tt['F'.toLowerCase()] = 32; log(tt.c);
// Frozen, cloned, read again and again
const fz = Object.freeze({ v: 1, get w() { return this.v + 1; }, set w(x) { log('set', x); } }); fz.w = 3; log(fz.w, fz); try { fz.v = 2; } catch (e) { log(e.message); } const cl = structuredClone({ n: 3, get sq() { return this.n * this.n; } }); cl.n = 5; log(cl.sq, cl);
let ticks = 0; const clock = { get now() { return ++ticks; } }; log(clock.now, clock.now, clock.now + clock.now, clock.now === clock.now, ticks); if (clock.now) log(clock.now); const lazy = { get value() { const v = ['made']; Object.defineProperty(this, 'value', { value: v }); return v; } }; log(lazy.value === lazy.value, lazy.value, Object.keys(lazy));
// Defined later
const od = { k: 1 }; log(od.v); Object.defineProperty(od, 'v', { get() { return this.k * 2; }, set(x) { this.k = x; }, configurable: true }); log(od.v, (od.v = 21), od.v, od, Object.keys(od)); Object.defineProperty(od, 'v', { enumerable: true }); log(Object.keys(od), od.v); Object.defineProperty(od, 'v', { get: () => 'other' }); log(od.v); od.v = 9; log(od.k, od.v); Object.defineProperty(od, 'v', { value: 'plain', writable: true }); log(od.v); od.v = 'w'; log(od.v, od);
Object.defineProperty(od, 'fix', { get: () => 1 }); for (const f of [() => Object.defineProperty(od, 'fix', { get: () => 2 }), () => Object.defineProperty(od, 'fix', { value: 2 }), () => Object.defineProperty(od, 'n', { get: 5 }), () => Object.defineProperty(od, 'n', { get() {}, value: 1 }), () => { od.fix = 1; }, () => delete od.fix]) try { f(); log('fine'); } catch (e) { log(e.name + ': ' + e.message); }
