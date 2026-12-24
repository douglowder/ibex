// Constructors that read a property before it has a value, directly or through a parent, a getter or a setter.
class A { constructor() { console.log(this.z, 'z' in this, this.w); this.z = 1; this.w = 'w'; } } new A();
class B { p = this.q; q = 2; constructor() { console.log(this.p, this.r); this.r = this.s; this.s = 3; } } console.log(new B());
class C { constructor() { this.t = 1; this.u = this.t + this.v; this.v = 5; } } console.log(new C());
class D { constructor(x) { if (x) this.a = 1; console.log(this.a, this.b); this.b = x; } } new D(1); new D(0);
class E { get double() { return this.v * 2; } constructor() { this.w = this.double; this.v = 1; } } console.log(new E(), new E().double);
class F { set level(x) { this.seen = [this.late, x]; } constructor() { this.level = 3; this.late = 4; } } console.log(new F());
class G { constructor() { const f = () => this.later; this.now = f(); this.later = 5; this.then = f(); } } console.log(new G());
class H { constructor() { if (this.kind === undefined) this.kind = 'none'; this.id = 1; } } class I extends H { kind = 'I'; id = 2; } console.log(new H(), new I());
class J { n = 0; constructor(k) { for (let i = 0; i < k; i++) this.n += this.step ?? 10; this.step = 1; this.add(); } add() { this.n += this.step; } } console.log(new J(3));
class K { constructor(o) { ({ a: this.a, b: this.b = 7 } = o); this.c = this.a + this.b; } } console.log(new K({ a: 1 }), new K({ a: 1, b: 2 }));
class L { set level(x) { this.seen = x; } } class M extends L { level = 5; z = 1; } const m = new M(); console.log(m, m.level, Object.keys(m)); m.level = 6; console.log(m.level, m.seen);
class N { get size() { return 1; } } class O extends N { constructor() { super(); this.a = this.size; this.b = 2; } } console.log(new O());
