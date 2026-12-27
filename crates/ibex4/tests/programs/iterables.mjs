// Objects with their own [Symbol.iterator].
const log = (...a) => console.log(...a);
class Range { constructor(a, b, s = 1) { this.a = a; this.b = b; this.s = s; } *[Symbol.iterator]() { for (let i = this.a; i < this.b; i += this.s) yield i; } }
const r = new Range(1, 6); let sum = 0; for (const x of r) sum += x; log(sum, [...r], Math.max(...r), Array.from(r), Array.from(r, (x) => x * 2), new Set(r), r);
const [p, , q, ...rest] = r; log(p, q, rest); for (const x of r) { if (x > 2) break; log(x); }
class List { constructor(...items) { this.items = items; } [Symbol.iterator]() { return this.items[Symbol.iterator](); } } log([...new List(1, 'two', null)], [...new List()]); for (const x of new List('a', 'b')) log(x);
class Values { constructor() { this.m = new Map(); } set(k, v) { this.m.set(k, v); return this; } [Symbol.iterator]() { return this.m.entries(); } keys() { return this.m.keys(); } } const vs = new Values().set('x', 1).set('y', 2); for (const [k, v] of vs) log(k, v); log(new Map(vs), Object.fromEntries(vs), [...vs.keys()]);
// Written out by hand
class Count { constructor(n) { this.n = n; } [Symbol.iterator]() { let i = 0; const n = this.n; return { next() { return i < n ? { value: i++, done: false } : { value: undefined, done: true }; } }; } } log([...new Count(4)]); let t = 0; for (const x of new Count(1000)) t += x; log(t);
const closing = (n) => ({ [Symbol.iterator]() { let i = 0; return { next: () => ({ value: i, done: i++ >= n }), return(v) { log('closed', i); return {}; } }; } });
for (const x of closing(5)) if (x === 2) break; for (const x of closing(2)) log(x); const [c1] = closing(3); log(c1); const [d1, d2, d3, d4] = closing(3); log(d1, d2, d3, d4); try { for (const x of closing(3)) throw new Error('body ' + x); } catch (e) { log(e.message); }
const f = () => { for (const x of closing(9)) if (x === 3) return x; }; log(f()); outer: for (const a of closing(2)) for (const b of closing(2)) { if (b === 1) continue outer; log(a, b); }
class Self { constructor() { this.i = 0; } next() { return this.i < 3 ? { value: this.i++, done: false } : { done: true }; } [Symbol.iterator]() { return this; } } log([...new Self()], [...new Self()].length);
// Trees, delegation, inheritance
class Tree { constructor(v, l, r) { this.v = v; this.l = l; this.r = r; } *[Symbol.iterator]() { if (this.l) yield* this.l; yield this.v; if (this.r) yield* this.r; } } const build = (a, b) => { if (a >= b) return null; const m = (a + b) >> 1; return new Tree(m, build(a, m), build(m + 1, b)); }; log([...build(0, 15)].join()); let ts = 0; for (const v of build(0, 200)) ts += v; log(ts);
class Even extends Range { *[Symbol.iterator]() { for (const x of super[Symbol.iterator]()) if (x % 2 === 0) yield x; } } log([...new Even(1, 9)]);
class Named extends Range { get name() { return 'n'; } } log([...new Named(0, 3)]); function* wrap(it) { const got = yield* it; log('got', got); yield 'end'; } log([...wrap(r)], [...wrap(new Count(2))], [...wrap([7, 8])], [...wrap('hi')]);
// Asked for by hand, on every kind of thing
const it = r[Symbol.iterator](); log(it.next(), it.next().value, [...it]); for (const x of [[1, 2], new Map([[1, 2]]), new Set([3])]) { log(typeof x[Symbol.iterator], [...x[Symbol.iterator]()]); } const g = wrap([1]); log(g[Symbol.iterator]() === g, [5, 6][Symbol.iterator]().next(), 'héy'[Symbol.iterator]().next().value, [...'a😀b'[Symbol.iterator]()]);
const isIterable = (x) => x != null && typeof x[Symbol.iterator] === 'function'; log([[], new Map(), r, {}, 5, null, { next() {} }, closing(1)].map(isIterable).join());
// Mixed: arrays here, objects of ours there
const all = [[1, 2], r, new Set([9]), new List(7, 8), new Count(2)]; let out = []; for (const a of all) { let n = 0; for (const x of a) n += x; out.push(n); } log(out, all.map((a) => [...a].length)); const add = (...xs) => xs.reduce((a, b) => a + b, 0); log(add(...r, ...[1, 2], ...new Count(3)));
// As a property: copied, not listed, printed
const o = { a: 1, *[Symbol.iterator]() { yield* [this.a, this.b]; }, b: 2 }; log(o, Object.keys(o), JSON.stringify(o), [...o]); const o2 = { ...o, b: 3 }; log([...o2], o2); const o3 = Object.assign({}, o, { a: 'A' }); log([...o3]); for (const k in o) log(k); const o4 = { x: 1 }; o4[Symbol.iterator] = function* () { yield this.x; }; log([...o4], o4); delete o4[Symbol.iterator]; try { log([...o4]); } catch (e) { log(e.name); }
for (const f of [() => new Map({}), () => { for (const x of { [Symbol.iterator]() { return 5; } }) ; }, () => { for (const x of { [Symbol.iterator]() { return { next() { return 1; } }; } }) ; }, () => { for (const x of 5) ; }, () => { let u; for (const x of u) ; }, () => Math.max(...{ b: 1 })]) try { f(); log('fine'); } catch (e) { log(e.name + ': ' + e.message); }
const given = Object.assign({ x: 1 }, { *[Symbol.iterator]() { yield 1; yield 2; }, y: 2 }); console.log([...given], Object.keys(given)); class Rounds { constructor(n) { this.n = n; } } const rounds = Object.assign(new Rounds(2), { [Symbol.iterator]: function* () { yield this.n; } }); console.log([...rounds], rounds.n);
// A copy can be gone over too, also one that had to ask a getter.
{
  const from = { get size() { return 2; }, *[Symbol.iterator]() { yield 1; yield this.size; } };
  const copy = { ...from }, more = Object.assign({ size: 7 }, from);
  console.log([...copy], [...more], Object.keys(copy).join());
}
// A copy of an object whose shape isn't known.
const kinds = [{ a: 1 }, { get size() { return 2; }, *[Symbol.iterator]() { yield 1; yield this.size; } }, { b: 1, [Symbol.iterator]: () => [7].values() }];
for (const x of kinds) { const c = { ...x }, d = Object.assign({}, x); try { console.log([...c], [...d]); } catch (e) { console.log(e.name); } }
