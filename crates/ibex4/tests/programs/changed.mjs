// Objects that changed since they were made, read among things that lack the property.
const log = (...a) => console.log(...a);
const read = (x) => [x.c, x.a, x.zz]; const get = (x) => x?.c;
const plain = { a: 1, c: 2 }, later = { a: 3, c: 4 }; later.zz = 5; const gone = { a: 6, c: 7, k: 1 }; delete gone.k; const froze = Object.freeze({ a: 8, c: 9 }), other = { d: 1 }, list = [1, 2];
for (const x of [plain, later, gone, froze, other, list, { ...later }, structuredClone(later), JSON.parse('{"c":10,"q":1}'), new Map(), () => 1]) log(read(x).join(), get(x)); for (const x of [null, undefined, 5, 'text', plain, froze]) log(get(x));
class P { constructor(a) { this.a = a; this.c = a + 1; } } class Q { constructor() { this.d = 1; } } const p1 = new P(1), p2 = new P(2), p3 = Object.freeze(new P(3)); p2.extra = 'e'; for (const x of [p1, p2, p3, new Q(), list, 7]) log(x.c, x.a, x.extra);
const many = {}; for (let i = 0; i < 90; i++) many['n' + i] = i; many.c = 'many'; for (const x of [many, plain, other, list]) log(x.c, x.n5); const hid = Object.defineProperty({ a: 1 }, 'c', { value: 'hidden' }); for (const x of [hid, plain, other]) log(x.c, Object.keys(x).length);
const acc = { get c() { return 'got'; }, a: 0 }; for (const x of [acc, plain, froze, other]) log(x.c, x.a); const nul = Object.create(null); nul.c = 'n'; for (const x of [nul, Object.create(null), plain]) log(x.c); let n = 0; for (let i = 0; i < 1000; i++) n += [plain, later, froze, other][i & 3].c ?? 100; log(n);
