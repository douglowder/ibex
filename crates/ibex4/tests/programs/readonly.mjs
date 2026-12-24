// Assigning to a property that only has a getter, whether or not anything reads it.
const t = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ': ' + e.message); } };
class A { a = 1; get w() { return this.a; } constructor(...m) { this.n = m.length; } } class B extends A { get v() { return 2; } set u(x) { this.a = x; } constructor() { super(); } } class C { a = 3; }
const o = new A(), p = new B(), q = new C(), all = [o, p, q];
t(() => ((o.w = 1, o))); t(() => ((p.w = 1, p))); t(() => ((q.w = 1, q))); t(() => ((p.v = 1, p))); t(() => { p.v = 2; return p; });
for (const x of all) t(() => (x.v = 5, x));
for (const x of all) t(() => { x.w = 5; return x; });
t(() => (p.u = 5, p));
