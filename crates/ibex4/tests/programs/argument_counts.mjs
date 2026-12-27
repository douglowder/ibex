// Functions that only ask how many arguments they got, however they are called.
function n() { return arguments.length }
function two(a, b) { return arguments.length < 2 ? `one ${a}` : arguments.length + ` ${a} ${b}` }
function rest(a, ...more) { return more.length }
const late = (a, b, ...more) => { let s = 0; for (let i = 0; i < 3; i++) s += more.length * i; return s };
function both(a, ...more) { return more.length ? more.length + more[0] : 'none' }
function kept(...all) { const x = all; return x.length }
function inside() { return [1, 2].map(() => arguments.length).join() }
function looped() { let s = ''; for (let i = 0; i < arguments.length; i++) s += i; return s }
function always(a) { return arguments.length }
const list = [1, 2, 3], none = [], many = Array.from({ length: 40 }, (_, i) => i);
console.log(n(), n(1), n(undefined), n(1, 2, 3), n(...list), n(...none), n(0, ...list, 4), n(...many), n(...list, ...many));
console.log(two(), two(1), two(1, undefined), two(1, 2, 3), two(...list), two(...none), two(5, ...none));
console.log(rest(), rest(1), rest(1, 2), rest(1, 2, 3, 4), rest(...list), rest(...none), rest(...none, 1, 2), rest(...many, 7));
console.log(late(), late(1, 2), late(1, 2, 3, 4), late(...many), both(), both(1), both(1, 2), both(...list), kept(1, 2), looped(1, 2, 3, 4), looped());
console.log(always(7), always(8), always(9));
try { console.log(inside(1, 2, 3)) } catch (e) { console.log(e.message) }
console.log(n.call(null, 1, 2), n.apply(null, list), n.apply(null), n.apply(null, none), n.bind(null, 1)(2, 3), n.call(), rest.call(null, 1, 2, 3), rest.apply(null, many));
console.log(list.map(n), list.map(rest).join(), [3, 1, 2].sort(function (a, b) { return arguments.length === 2 ? a - b : 0 }), list.reduce(function () { return arguments.length }, 0), list.forEach(n));
const any = [n, two, rest, late, both, looped];
for (const f of any) console.log(f(), f(1), f(1, 2), f(1, 2, 3), f(...list, 5));
class A { constructor() { this.n = arguments.length } get x() { return arguments.length } set x(v) { this.m = arguments.length } count() { return arguments.length } static s(...a) { return a.length } }
class B extends A { }
class C extends B { constructor(a, ...b) { super(a, ...b); this.k = b.length } }
class D extends C { constructor() { super(...arguments); this.d = arguments.length } }
const b = new B(1, 2);
b.x = 5;
console.log(new A().n, new A(1).n, new A(undefined, 2).n, new A(...many).n, new B().n, b, b.x, new B(...list).n, new C(), new C(1, 2, 3), new C(...many).k, new D(1, 2), b.count(1, 2, 3), A.s(), A.s(...list), B.s(1));
function* g() { yield arguments.length; yield arguments.length + 1 } async function w() { await null; return arguments.length }
console.log([...g(1, 2)].join(), new Map([[1, 2]]).forEach(n), 'abc'.replace(/b/, function () { return arguments.length }));
w(1, 2, 3).then((x) => console.log(x));
let sum = 0; for (let i = 0; i < 1000; i++) sum += n(i) + rest(i, i, i) + (i & 1 ? n : rest)(i, i); console.log(sum);
