// What objects are called in messages about properties that can't be set.
const t = (f) => { try { console.log(f()); } catch (e) { console.log(e.message); } };
const both = (o) => { t(() => { o.v = 2; }); t(() => { o.w = 3; }); };
const add = (o) => { Object.defineProperty(o, 'w', { value: 1 }); Object.defineProperty(o, 'v', { get() { return 1; } }); return o; };
class A { } class B { } class C extends A { } class D extends Error { } class E extends B { } class G { static name = 'Other'; }
both(add({})); both(add({ toString() { return 'mine'; } })); both(add(Object.create(null))); both(add({ constructor: 5 })); both(add({ constructor: A })); both(add({ constructor: function () { } })); both(add({ constructor: (() => () => 1)() }));
both(add(new A())); both(add(new B())); both(add(new C())); both(add(new D('msg'))); both(add(new Error('plain'))); both(add(new TypeError())); both(add(new E())); both(add(new G()));
for (const x of [new Map(), new Set([1]), [1, 2]]) { Object.defineProperty(x, 'w', { value: 1 }); t(() => { x.w = 3; }); }
const e = add(new RangeError('text')); e.name = 'Mine'; both(e); const o = add({}); o.constructor = 'own'; both(o); const p = add({}); p.toString = () => 'late'; both(p); const q = add({}); q.toString = undefined; both(q);
t(() => new Promise({})); t(() => [1].map({})); t(() => [1].map(new B())); t(() => [1].map(Object.create(null))); t(() => [1].map(new D('m'))); t(() => [1].map([2])); t(() => [3, 1].sort({})); t(() => new Promise(new C())); t(() => 'a' in 'b'); t(() => new Map([5])); t(() => ({}) instanceof 5); t(() => [].reduce(new Error('x')));
