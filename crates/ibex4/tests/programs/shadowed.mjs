// An own property that stands before an accessor of the class, until it's gone.
class A { c; constructor() { delete this.c; } start(x) { this.c = x; } }
class B extends A { constructor(x) { super(); this.start(x); } set c(v) { this.got = v; } get c() { return 'got ' + this.got; } }
const b = new B(4); console.log(b, b.c, Object.keys(b)); class D extends B { c = 'own'; } const d = new D(5); console.log(d, d.c); delete d.c; console.log(d.c); d.c = 9; console.log(d.c, Object.keys(d));
class E extends Error { constructor(x) { super(x > 1 ? 'big' : undefined); } set message(v) { this.saw = v; } } for (const x of [1, 2]) { const e = new E(x); e.message = 'new'; console.log(Object.keys(e), e.message, e.saw); }
for (const o of [b, d, { c: 1 }]) { o.c = 'all'; console.log(o.c, o.got); }
