// Fields of derived classes, and when they get their values.
const log = []; const say = (x) => { log.push(x); return x; };
class A { a = say('a'); constructor(x = say('param A')) { this.x = x; say('A:' + this.b); } }
class B extends A { b = say('b'); c; constructor(y = say('param B')) { say('before'); super(y + 1); say('after ' + this.b + this.x); this.d = 1; } }
class C extends B { e = this.b + this.d; f = () => this.e; constructor() { super('q'); } }
class D extends C { g = [1]; h = { z: this.g.length }; }
for (const o of [new A(), new B(), new C(), new D()]) console.log(o, Object.keys(o).join());
console.log(log.join(' ')); console.log(new C().f(), new D().h.z);
class E extends A { constructor(n) { if (n) super('yes'); else super('no'); } i = 5; } console.log(new E(1), new E(0));
class F extends Error { code = 'E1'; constructor(m) { super(m + '!'); this.more = this.code + 2; } } const e = new F('bad'); console.log(e.message, e.code, e.more, e instanceof F, Object.keys(e));
class G extends A { m = 1; n = 'two'; constructor() { super(3); this.m += 1; } } const gs = [new G(), new G()]; gs[0].m += 5; console.log(gs.map((g) => g.m), gs.map((g) => g.n));
class S0 { constructor(x) { if (x === 5) this.e = 5; } } class S1 extends S0 { q = 7; constructor(x) { super(x); } }
for (const o of [new S1(1), {}, new S1(5)]) { const { e, ...rest } = o; console.log({ ...o }, rest, Object.keys(o)); }
