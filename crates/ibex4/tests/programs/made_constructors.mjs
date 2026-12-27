// Constructors made by functions that run more than once.
function make(tag, up) {
  function Made(x) { this.x = x; this.tag = tag }
  if (up) { Made.prototype = Object.create(up.prototype); Made.prototype.constructor = Made }
  Made.prototype.show = function () { return tag + this.x };
  Made.stat = tag + '!';
  return Made;
}
const A = make('a'), B = make('b'), C = make('c', A);
const a = new A(1), b = new B(2), c = new C(3);
console.log(a.show(), b.show(), c.show(), A.stat, B.stat);
console.log(a instanceof A, a instanceof B, b instanceof B, c instanceof A, c instanceof C, a instanceof C, A.prototype === B.prototype);
console.log(a.constructor === A, b.constructor === B, c.constructor === C);
A.prototype.extra = 1;
console.log(a.extra, b.extra, c.extra);
const list = [A, B, C].map((K, i) => new K(i));
console.log(list.map((x) => x.show()).join(), list.map((x) => list.filter((y) => y instanceof x.constructor).length).join());
function counter() { let n = 0; return function Count() { this.id = ++n } }
const K1 = counter(), K2 = counter();
console.log(new K1().id, new K1().id, new K2().id, new K1() instanceof K2, new K1() instanceof K1);
const o = { F: function (v) { this.v = v } };
o.F.prototype.g = function () { return this.v + 1 };
console.log(new o.F(4).g(), new (o['F'])(5).g());
const spread = [1, 2, 3];
function Sum(...n) { this.s = n.reduce((x, y) => x + y, 0) }
console.log(new Sum(...spread, 4).s, new Sum().s);
for (const bad of [() => 1, { m() { } }.m, async function () { }, 5, undefined, {}]) try { new bad(); console.log('no') } catch (e) { console.log(e.name, e.message) }
console.log((() => 1).prototype, typeof (function () { }).prototype, Math.max.prototype);
