// Classes without a constructor of their own hand all arguments on.
class A { constructor(...more) { this.a = more.length; this.b = more[0]; } } class B extends A { x = 1; } class C extends A { } class D extends C { }
console.log(new B(1), new B(5, 1, 2, 3), new C(5, 6), new D('q'), new B(...[1, 2]));
class E { constructor(p, ...more) { this.p = p; this.m = more; } } class F extends E { } class G extends F { z = 2; } console.log(new F(1, 2, 3), new G(1), new G(), new G(1, 2));
class H { constructor(p = 4, q) { this.p = p; this.q = q; } } class I extends H { } console.log(new I(), new I(1), new I(1, 2), new I(1, 2, 3));
class J { constructor() { this.n = new.target.name; } } class K extends J { } console.log(new K(1), new K());
