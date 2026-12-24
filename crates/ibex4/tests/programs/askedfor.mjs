// Methods and getters that the program only asks for, or only runs into.
const t = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ': ' + e.message); } };
class A { a = 1; [Symbol.iterator]() { let i = 0; return { next: () => ({ done: i >= 3, value: i++ }) }; } } class B extends A { } class C { b = 2; }
const a = new A(), b = new B(), c = new C();
for (const x of [a, b, c]) t(() => (typeof x[Symbol.iterator]));
t(() => typeof a[Symbol.iterator]); t(() => typeof b[Symbol.iterator]); t(() => typeof c[Symbol.iterator]);
for (const x of [a, b, c]) t(() => x[Symbol.iterator] === undefined);
for (const x of [a, b]) t(() => typeof x[Symbol.iterator]);
class M { m() { return 1; } get g() { return 2; } set s(v) { } n() { } } class N extends M { q = 1; } class O { z = 1; }
const mm = new M(), nn = new N(), oo = new O(), ms = [mm, nn, oo];
for (const x of ms) t(() => typeof x.m); for (const x of ms) t(() => x.n === undefined); for (const x of ms) t(() => x.m ? 1 : 2); for (const x of ms) t(() => x.s); for (const x of ms) t(() => !!x.g);
