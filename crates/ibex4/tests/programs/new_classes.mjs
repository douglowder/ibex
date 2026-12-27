// Classes that are only known at run time to be there: as parents, and with `new`.
const show = (...a) => console.log(...a);
const fails = (f) => { try { return f(); } catch (e) { return `${e.name}: ${e.message}`; } };
const pick = [3, 1, 2].sort()[0];

// Made by a function that runs after the class was first seen.
let P;
function make() { P = class Q { m() { return 'm'; } static s() { return 's'; } get g() { return 'g' + this.x; } x = 1; }; }
const late = () => P;
make();
class A extends late() { k() { return 'k' + this.m() + this.g; } }
A.extra = 5;
show(A.s(), new A().k(), A.extra, new A().x, Object.keys(new A()).join());

// A variable that may hold nothing.
let Maybe, Never;
if (pick === 1) Maybe = class Yes { constructor(a, b = 2) { this.a = a; this.b = b; } sum() { return this.a + this.b; } };
if (pick === 2) Never = class No { constructor() { this.n = 1; } };
show(new Maybe(1).sum(), new Maybe(1, 5).sum(), fails(() => new Never().n), fails(() => new Never(1, 2, 3)));
class FromMaybe extends Maybe { constructor() { super(10, 20); this.c = 30; } sum() { return super.sum() + this.c; } }
show(new FromMaybe().sum(), new FromMaybe() instanceof Maybe, FromMaybe.name);
show(fails(() => { class FromNever extends Never { q() { return 1; } } return typeof FromNever; }));

// One of several.
class One { constructor(x) { this.x = x; } who() { return 'one ' + this.x; } static of() { return 'One'; } }
class Two { constructor(x, y) { this.y = y; this.x = x; } who() { return 'two ' + this.x + ' ' + this.y; } static of() { return 'Two'; } }
class Three extends Two { constructor(x) { super(x, 'three'); } }
const kinds = [One, Two, Three, One];
for (const K of kinds) { const o = new K(pick, 'y'); show(o.who(), o instanceof Two, o.constructor === K, K.of()); }
let n = 0;
for (let i = 0; i < 300; i++) { const o = new kinds[i % 4](i, -i); n += o.x + o.who().length; }
show(n);

// Not only classes.
const table = { map: Map, set: Set, err: RangeError, one: One, no: undefined, num: 5, str: 'abc', arrow: () => 1, method: { m() {} }.m, max: Math.max, parse: parseInt, obj: { a: 1 }, arr: [1, 2], nul: null, yes: true };
for (const k in table) { show(k, fails(() => { const o = new table[k](); return o instanceof Error ? String(o) : o instanceof One ? o.who() : o.size; })); }
let calls = 0;
const count = () => ++calls;
show(fails(() => new Never(count(), count())), calls, fails(() => new table.no(count())), calls, fails(() => new (pick === 1 ? table.num : One)(count())), calls);
const ns = { a: { B: One, C: undefined } };
show(new ns.a.B(7).who(), fails(() => new ns.a.C(7)), fails(() => new ns.a[['C', 'B'][pick - 1]](8)));

// Things that can't be a parent.
const bad = { undef: undefined, num: 5, str: 'abc', obj: { a: 1 }, arr: [1, 2], tru: true, map: new Map(), re: /x/g, err: new Error('boo'), one: new One(1) };
for (const k in bad) show(k, fails(() => { class X extends bad[k] {} return X.name; }));

// Spread arguments.
const args = [4, 5];
for (const K of kinds) show(new K(...args).who());
show(fails(() => new Never(...args)));
