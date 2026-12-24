// Copying, listing and testing objects.
let seed = 11;
const random = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;
const show = (...a) => console.log(a.map((x) => (typeof x === 'object' ? JSON.stringify(x) : String(x))).join(' '));
const words = 'the quick brown fox jumps over the lazy dog id name value tags on last from 7 12 3 length'.split(' ');
// Objects of several shapes: some with properties added later, some with values that don't fit where the others have them.
const O = Array.from({ length: 60 }, (_, i) => ({ id: i, name: words[i % 9], value: i * 3, tags: [i], on: i % 3 === 0 }));
for (let i = 0; i < 60; i++) {
  if (i % 4 === 1) O[i].last = O[i - 1];
  if (i % 5 === 2) O[i].from = i / 2;
  if (i % 7 === 3) O[i].value = 'text' + i;
  if (i % 11 === 5) O[i].id = null;
  if (i % 13 === 7) delete O[i].name;
  if (i % 6 === 5) { O[i].extra = i; O[i].more = 'm' + i; O[i][3] = 'three'; O[i][1] = 'one'; }
  if (i % 17 === 4) Object.defineProperty(O[i], 'hidden', { value: i, enumerable: false });
  if (i % 19 === 6) Object.freeze(O[i]);
}
const text = (o) => JSON.stringify(o, null, 0).slice(0, 220);
for (let round = 0; round < 3; round++) for (let i = 0; i < 60; i++) {
  const o = O[i], a = { ...o, value: i }, b = { id: 1, z: 2, ...o }, { id, name, ...rest } = o, c = Object.assign({}, o), d = Object.assign({ name: 'mine', q: 1 }, o, { on: 5 }, O[(i * 7) % 60]), e = { ...o, ...O[(i + 1) % 60], last: null };
  if (round === 0 || i % 9 === 0) show(text(a), text(b), text(rest), text(c), text(d), text(e), Object.keys(a).join(), Object.keys(b).length, 'hidden' in a);
  a.fresh = 1; b.id = 'x'; c.value = {}; rest.tags = 5;
  if (a.fresh + (b.id === 'x') + typeof c.value + rest.tags !== '2object5') show('written wrong', i);
}
// Classes, setters, read-only properties, functions and arrays as targets or sources.
class Box { constructor(o) { this.w = 1; Object.assign(this, o); } set size(v) { this.w = v; this.h = v; } get size() { return this.w * 10; } area() { return this.w * this.h; } }
for (let i = 0; i < 4; i++) show(new Box({ h: i, w: 2 }), new Box({ size: i }), new Box({ h: 3, size: 4, color: 'red' }).area(), { ...new Box({ h: 2, size: 7 }) }, Object.keys(new Box({ h: 1 })));
for (let i = 0; i < 3; i++) { const f = Object.freeze({ a: 1, b: i }); try { Object.assign(f, { a: 2 }); show('no error'); } catch (e) { show(e.name, e.message); } try { Object.assign(f, { c: 2 }); show('no error'); } catch (e) { show(e.name, e.message); } }
for (let i = 0; i < 3; i++) { const p = { a: 1, b: 2 }; Object.defineProperty(p, 'b', { value: 3, writable: false }); try { Object.assign(p, { a: 5, b: 6 }); show('no error'); } catch (e) { show(e.name, p); } }
for (const bad of [undefined, null]) { try { Object.assign(bad, {}); show('no error'); } catch (e) { show(e.name, e.message); } for (const f of [() => Object.keys(bad), () => Object.entries(bad), () => { for (const [k, v] of Object.entries(bad)) show(k, v); }, () => Object.keys(bad).length, () => Object.entries(bad).map(([k]) => k)]) try { f(); show('no error'); } catch (e) { show(e.name, e.message); } }
show({ ...null, ...undefined, ...5, ...true, a: 1 }, Object.assign({ x: 1 }, null, undefined, 7), Object.assign({}, { a: undefined }).a, 'a' in Object.assign({}, { a: undefined }));
{ const log = []; const v = (n) => { log.push(n); return { [n]: log.length }; }; show(Object.assign({ first: log.push('lit') }, v('a'), v('b'), { a: log.push('c') }), log); }
{ const src = { a: 1, b: 2 }; const t = Object.assign({ k: 1 }, src, (src.a = 9, { c: src.a })); show(t); }
{ const fn = Object.assign(() => 5, { extra: 1, more: 'x' }); show(fn(), fn.extra, fn.more); const arr = Object.assign([1, 2], { note: 'n' }); show(arr.length, arr.note); }
// Dictionaries.
const dict = (n) => { const o = {}; for (let i = 0; i < n; i++) { const k = random(3) ? words[random(words.length)] : 'k' + random(20); o[k] = (o[k] || 0) + i; } return o; };
for (let i = 0; i < 25; i++) {
  const o = dict(i * 2), p = dict(5), q = { ...o }, r = { ...o, ...p, z: 1 }, s = Object.assign({}, p, o); let t = '';
  if (i % 3 === 0) delete o.the, delete o['7'];
  for (const k in o) t += k + o[k] + ';';
  let u = 0; for (const [k, v] of Object.entries(o)) { if (v % 5 === 4) continue; if (v > 60) break; u += v * k.length; }
  show(i, t, u, Object.keys(o), Object.values(o), Object.entries(p), q, r, s, Object.keys(o).length, Object.keys(o).length === Object.values(o).length);
  q.the = -1; if (o.the === -1) show('shared');
}
// `Object.entries` taken apart.
for (const o of [{ a: 1, b: 'two', c: [3] }, {}, { 5: 'five', x: 1, 2: 'two' }, O[1], O[5], dict(30), ['p', 'q'], 'str', 5]) {
  const e = Object.entries(o).map(([k, v]) => k + '=' + v), f = Object.entries(o).map((p, i) => [i, ...p]), g = Object.entries(o).filter(([k, v]) => k > 'a'), h = Object.entries(o).filter((p) => p[1]).map(([k]) => k);
  const all = []; Object.entries(o).forEach(([k, v], i) => { all.push(k, i); }); outer: for (const [k, v] of Object.entries(o)) { for (const c of k) { if (c === 'b') continue outer; if (c === 'q') break outer; all.push(c, v); } }
  for (const pair of Object.entries(o)) { pair.push('added'); all.push(pair.length, pair[0]); } let last; for (last of Object.entries(o)); for (const { length, 0: k } of Object.entries(o)) all.push(length, k);
  show(e, f, g, h, text(all), last, Object.entries(o).some(([k, v]) => v === 1), Object.entries(o).every(([k]) => k.length < 6), Object.entries(o).find(([k, v]) => typeof v === 'string'), Object.entries(o).reduce((s, [k, v]) => s + k + typeof v, ''), Object.entries(o).flatMap(([k, v]) => (typeof v === 'number' ? [k, v] : k)));
}
{ const o = { a: 1, b: 2, c: 3 }; const seen = []; for (const [k, v] of Object.entries(o)) { seen.push(k, v); delete o.c; o.b = 20; o.d = 4; } show(seen, o); const t = []; for (const k in o) { t.push(k); delete o.d; o.e = 1; } show(t); }
{ const get = (o) => { for (const [k, v] of Object.entries(o)) if (v === 2) return k; return 'none'; }; show(get({ a: 1, b: 2 }), get({}), get({ q: 2 })); try { for (const [k, v] of Object.entries({ a: 1 })) throw new Error(k + v); } catch (e) { show(e.message); } }
show(Object.fromEntries(Object.entries({ a: 1, b: 2 }).map(([k, v]) => [k + k, v * 2])), Object.entries({ b: 1, a: 3, c: 2 }).sort((x, y) => y[1] - x[1]), Object.entries({ a: 1 }).map(function ([k, v]) { return this === undefined ? k + v : 'this'; }));
// Classes and what is an instance of them.
class A { constructor() { this.t = 1; } } class B extends A { constructor() { super(); this.b = 2; } } class C extends B {} class D extends A {} class E {} class Bad extends Error {} class Worse extends Bad {}
const things = [new A(), new B(), new C(), new D(), new E(), {}, [], null, undefined, 5, 'x', () => 1, new Bad('m'), new Worse('w'), new TypeError('t'), new Map(), O[3]];
for (const x of things) show([x instanceof A, x instanceof B, x instanceof C, x instanceof D, x instanceof E, x instanceof Bad, x instanceof Worse, x instanceof Error, x instanceof TypeError, x instanceof Map, x instanceof Array].map(Number).join(''));
{ const own = [new A(), new B(), new C(), new D()]; let s = ''; for (const x of own) { x.later = 1; s += x instanceof B ? 'b' + x.b : x instanceof D ? 'd' : 'a'; if (!(x instanceof A)) s += '!'; } show(s); }
// Names computed at run time, on objects that don't have them.
const price = { the: 1, fox: 2, dog: 3, lazy: 4 }, prices = [price, { fox: 5, extra: 1 }, { cat: 1 }];
for (let r = 0; r < 2; r++) for (const w of [...words, 'f' + 'ox', 'd' + 'og'.repeat(r + 1), 'extr' + 'a', '', 'é', 'fo\u4e00']) show(w, price[w], price[w] ?? 0, prices.map((p) => p[w]).join(), w in price, price.hasOwnProperty(w), Object.hasOwn(price, w));
{ const o = {}; for (const k of ['a', 'b', 'c7']) o[k] = 1; show(['a', 'x', 'c' + 7, 'hasOwnProperty', 'toString', 'length'].map((k) => [o.hasOwnProperty(k), Object.hasOwn(o, k), k in o].map(Number).join('')), typeof o.hasOwnProperty, typeof o.toString, o.length, o.nothing); }
{ const o = {}; for (const k of ['a', 'hasOwn' + 'Property']) o[k] = (x) => 'mine ' + x; show(o.hasOwnProperty('a'), typeof o.valueOf); }
{ const o = { a: 1 }; const k = ['a', 'zz', 'b'][random(1) + 1]; show(o[k]); o.zz = 5; show(o[k]); }
// Errors.
for (let i = 0; i < 4; i++) { const e = [new Error('e' + i), new TypeError('t'), new Error(), new Bad('b' + i), new RangeError(i), new Error(undefined), new Error('')][i % 7]; show(e.message, e.name, String(e), Object.keys(e), e.stack.split('\n')[0], 'message' in e, Object.hasOwn(e, 'message'), Object.hasOwn(e, 'name')); e.message = 'other'; e.code = i; show(String(e), Object.keys(e), { ...e }); }
