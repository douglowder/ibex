// Classes that nothing is made from directly, only from classes based on them.
class P { constructor(n) { this.n = n; } hello() { return 'P' + this.n; } get twice() { return this.n * 2; } }
class Q extends P {} class R extends Q { constructor() { super(3); } hello() { return super.hello() + 'R'; } }
for (const x of [new Q(1), new R()]) console.log(['hello', 'twice', 'n', 'other'].map((k) => typeof x[k]).join(), x.hello(), x instanceof P, x instanceof Q, x instanceof R, 'hello' in x, x);
class E0 {} class E1 extends E0 { constructor() { super(); this.k = 1; } } class E2 extends E0 {} class Z extends P { constructor() { super(1); } }
console.log([new Q(1), new R(), new Z(), new E1(), new E2()].map((x) => [P, Q, R, Z, E0, E1, E2].map((c) => Number(x instanceof c)).join('')).join(' '));
console.log(new Q(1) instanceof P, new R() instanceof P, new E1() instanceof E0, new E2() instanceof E0, new E2() instanceof E1);
const now = Math.random() < 2;
class A { who() { return 'A'; } } class B { who() { return 'B'; } }
class X extends (now ? B : A) {} class Y extends (now ? A : B) {} class W extends (!now ? B : A) {}
for (const x of [new X(), new Y(), new W()]) console.log(x instanceof A, x instanceof B, x.who(), x[['who'][0]]());
class MyError extends Error { constructor(m) { super(m); this.extra = 1; } } class Worse extends MyError {}
const w = new Worse('bad'); console.log(w instanceof MyError, w instanceof Error, w instanceof Worse, w instanceof TypeError, w.message, w.extra);
