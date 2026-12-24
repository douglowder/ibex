// Constructors that remove what they or a parent made.
class A { constructor(x) { this.a = 1; delete this.a; this.b = 2; if (x) this.a = 3; } } console.log(new A(0), new A(1));
class B { constructor() { delete this.a; this.b = 1; this.a = 2; this.c = 3; } } console.log(new B(), Object.keys(new B()).join());
class C { constructor() { this.a = 1; this.b = 2; } } class D extends C { constructor() { super(); delete this.a; this.c = 3; this.a = 4; } } console.log(new D(), new C(), Object.keys(new D()).join());
class E { constructor(x) { this.a = 1; this.b = 2; this.c = 3; if (x) delete this[x]; } } for (const k of ['', 'a', 'b', 'c', 'z']) console.log(Object.keys(new E(k)).join(), JSON.stringify(new E(k)));
const o = new C(); delete o.a; o.c = 1; o.a = 5; console.log(o, 'a' in new C(), Object.entries(new C()));
class F extends Error { constructor(m) { super(m); this.a = 1; this.b = 2; } } const f = new F('m'); delete f.a; console.log(Object.keys(f), Object.keys(new F('n')), f.a, f.message); delete f.message; console.log(f.message === '');
class Z { constructor(x) { this.d = x; this.k = x; } }
const all = [new Z(2), {}]; for (const o of all) console.log(JSON.stringify(o)); for (const o of all) delete o.d; for (const o of all) { console.log(o); o.d = 1; console.log(o); }
class Y { a = 5; constructor(x) { delete this.a; this.a = x; this.c = x; } } console.log(Object.keys(new Y(1)).join(), new Y(2));
