// Methods that are never called, only asked for.
class A { own() { return 1; } static make() { return 2; } get size() { return 3; } } class B extends A { extra() {} }
const names = ['own', 'extra', 'size', 'missing', 'toString', 'constructor'.slice(0, 3)];
for (const o of [new A(), new B(), {}]) console.log(names.filter((n) => n in o).join());
for (const o of [new A(), new B()]) console.log(['own', 'extra'].map((n) => typeof o[n]).join(), o['ex' + 'tra'] ? 'yes' : 'no', 'own' in o, Object.hasOwn(o, 'own'));
class C { hidden() {} } const c = new C(); console.log('hidden' in c, typeof c.hidden, c.hidden === new C().hidden, c.hidden.name);
const f = Object.freeze({ a: 1 }); for (const k of ['a', 'b']) try { Object.defineProperty(f, k, { value: 2 }); } catch (e) { console.log(e.name, e.message); }
