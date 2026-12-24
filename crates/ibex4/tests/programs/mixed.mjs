// Methods picked by prototype, properties that are missing, `typeof` anything, and receivers that are text or something else.
class Shape { constructor(o) { Object.assign(this, o); } area() { return 0; } get kind() { return 'shape'; } name() { return `${this.kind} ${this.area()}`; } }
class Square extends Shape { area() { return this.side ** 2; } get kind() { return 'square'; } }
class Circle extends Shape { area() { return 3 * this.r * this.r; } }
class Dot { constructor(x) { this.x = x; if (x > 2) this.big = true; } area() { return -this.x; } name() { return 'dot ' + this.area(); } }
const all = [new Square({ side: 3 }), new Circle({ r: 2, extra: 1 }), new Dot(1), new Dot(5), new Square({ side: 4, colour: 'red' }), new Shape({}), new Dot(3)];
let sum = 0;
for (let i = 0; i < 40; i++) { const s = all[i % all.length]; s['t' + (i % 3)] = i; sum += s.area(); }
console.log(sum, all.map((s) => s.name()).join(), all.map((s) => s.colour ?? s.big ?? '-').join());
for (const s of all) console.log(s.area(), s.side, s.r, s.extra, s.big, s.kind, s.t1, Object.keys(s).join());
delete all[0].side; console.log(all[0].area(), all[0].side, 'side' in all[0]);
// Missing properties, on objects of every sort
const things = [{ a: 1 }, { b: 2 }, { a: undefined, c: 3 }, { ...{ a: 4 }, d: 1 }, Object.assign({}, { b: 5, a: 6 }), { e: 1, f: 2, g: 3 }];
const many = {}; for (let i = 0; i < 80; i++) many['k' + i] = i;
things.push(many, { ...many, a: 'last' });
Object.defineProperty(things[1], 'a', { value: 'hidden', enumerable: false });
delete things[3].a;
const read = (o) => [o.a, o.b, o.c, o.d, o.toString === undefined, o.k7].map(String).join('|');
for (const o of things) console.log(read(o));
const maybe = [{ a: 1 }, null, { b: 1 }, undefined, { a: 2, b: 3 }];
for (const o of maybe) { console.log(o?.a, o?.b); try { console.log(o.a); } catch (e) { console.log(e.message); } }
class Cached { get value() { return this.kept ??= this.make(); } make() { this.made = (this.made ?? 0) + 1; return { n: this.made }; } }
const c = new Cached(); console.log(c.kept, c.value, c.value === c.kept, c.made);
// typeof
const kinds = [1, 1.5, NaN, -0, 'a', 'abc', 'é'.repeat(3), 'x'.repeat(40) + 1, true, false, null, undefined, {}, [], () => 1, class {}, Math.max, new Map(), new Set(), /x/, new Error('x'), new Uint8Array(1), Promise.resolve(1), [].values(), function named() {}, parseInt, new Dot(1)];
const count = {};
for (let i = 0; i < 90; i++) { const k = kinds[i % kinds.length]; const t = typeof k; count[t] = (count[t] ?? 0) + 1; }
console.log(kinds.map((k) => typeof k).join(), JSON.stringify(count));
console.log(kinds.map((k) => (typeof k === 'object' ? 1 : 0) + (typeof k === 'function' ? 2 : 0) + (typeof k !== 'object' ? 4 : 0) + (typeof k == 'undefined' ? 8 : 0)).join(''));
const which = (v) => { switch (typeof v) { case 'string': return 's' + v.length; case 'number': return 'n' + v; case 'object': return v === null ? 'null' : 'o'; case 'function': return 'f' + v.name; case 'undefined': return 'u'; default: return '?' + v; } };
console.log(kinds.map(which).join());
const swap = (v) => { let t = typeof v; if (t === 'function') t = typeof v(); return t; };
console.log([1, 'a', () => 1, () => 'b', () => null, () => () => 1, null].map(swap).join());
// Text or something else
const put = (v) => { const r = []; for (let i = 0; i < v.length; i++) r.push(v.charCodeAt(i)); return r.join(); };
const field = (type, v) => (type === 0 ? v + 1 : put(v));
console.log(field(0, 7), field(1, 'abc'), field(1, 'é€'), field(0, 1.5));
const show = (v) => { try { return v.trim(); } catch (e) { return `${e.name}: ${e.message}`; } };
console.log([' a ', 5, true, null, undefined, [1], { trim: () => 'mine' }, { trim: 4 }, 'b '].map(show).join(' ; '));
const at = (v, i) => { try { return v.at(i); } catch (e) { return e.message; } };
console.log([at('abc', -1), at([1, 2, 3], -1), at(5, 1), at(new Uint8Array([7, 8]), 1), at({ at: (i) => i * 2 }, 4)].join());
const len = (v) => { try { return v.concat('z').length; } catch (e) { return e.message; } };
console.log([len('ab'), len([1]), len(7), len(null)].join());
