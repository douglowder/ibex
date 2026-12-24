// Fields whose values mention variables, functions and classes of the program.
const LIMIT = 10; let n = 0; const next = () => ++n; const table = { a: [1, 2], b: 'text' }; const KEY = 'dyn' + next();
class A { id = next(); list = table.a; copy = [...table.a, n]; f = (x) => x + this.id + n; [KEY] = 'named'; } const a = new A(), b = new A(); console.log(a, b, a.f(1), a.list === b.list, a.copy === b.copy, a[KEY]);
class B extends A { inner = new A(); again = this.id * 2; limit = LIMIT; constructor(x) { super(); this.x = x ?? next(); } } console.log(new B(5), new B().x, n);
class C { made = next() % 2 ? { k: next() } : null; deep = { get: () => this.made, own: [KEY] }; } for (let i = 0; i < 3; i++) { const c = new C(); console.log(c.made, c.deep.get() === c.made, c.deep.own); }
function use() { return new D().v; } let later = 'set'; class D { v = later; } console.log(use()); later = 'changed'; console.log(use(), new D());
class E { v = after; } const after = 'known'; console.log(new E().v); class F { v = soon; } try { new F(); } catch (e) { console.log(e.name, e.message); } let soon = 1; console.log(new F().v);
