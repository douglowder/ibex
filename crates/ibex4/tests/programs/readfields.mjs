// Fields and constructors that read a field before and after it gets its value.
const K = 'key';
class A { p = this.c; c = 5; q = this.c; [K] = this.key; r = this.key; key = 'x'; s = this.key; constructor() { this.e = this.c; this.c = 6; this.f = this.c; } } console.log(new A());
class B extends A { c = this.c + 1; t = this.c; u = this.f; constructor(x) { const before = x; super(); this.v = before + this.c; } } console.log(new B(1));
class C { n = 1; m = this.n++; o = this.n; set z(x) { this.n = 10; } constructor() { const a = this.n; this.z = 1; this.w = [a, this.n]; } } console.log(new C());
class D { z = this.n; set n(x) { this.saw = x; } get n() { return this.saw; } constructor() { this.n = 3; this.after = this.n; } } class E extends D { n = 7; y = this.n; } console.log(new D(), new E());
class Q0 { p0 = this.c; c = 5; constructor() { this.e = this.c; } } console.log(Object.keys(new Q0()).join(), new Q0());
class Q1 { p0 = this.c; c = 5; e = 6; } console.log(Object.entries(new Q1()).join(), new Q1());
