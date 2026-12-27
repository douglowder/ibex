// Old and new styles together, seen through functions that know nothing.
const look = (o) => { const out = []; for (const k in o) out.push(k); return out.join() };
const any = [1, 'a', null, undefined, [1], { a: 1 }, () => 1];
function Shape(n) { this.n = n }
Shape.prototype = { constructor: Shape, area() { return 0 }, describe() { return `${this.constructor.name} ${this.n} ${this.area()}` } };
function Square(s) { Shape.call(this, 'square'); this.s = s }
Square.prototype = Object.create(Shape.prototype, undefined);
Square.prototype.constructor = Square;
Square.prototype.area = function () { return this.s ** 2 };
class Circle { constructor(r) { this.n = 'circle'; this.r = r } area() { return Math.round(this.r * 10) } }
Circle.prototype.describe = Shape.prototype.describe;
for (const s of [new Shape('none'), new Square(3), new Circle(2)]) {
  console.log(s.describe(), look(s), Object.keys(s).join(), s instanceof Shape, 'area' in s, s.hasOwnProperty('area'));
  console.log(s, JSON.stringify(s), String(s));
}
any.push(new Square(1), new Shape('x'), Square, Circle, Shape.prototype);
for (const x of any) {
  let t = typeof x;
  try { t += ' ' + (x instanceof Shape) + ' ' + (x instanceof Square) + ' ' + (x instanceof Object) } catch (e) { t += e.message }
  try { t += ' ' + typeof x.area + ' ' + typeof x.prototype } catch (e) { t += ' ' + e.name }
  console.log(t);
}
// Long chains.
let top = { deep: 'bottom', depth: 0 };
for (let i = 1; i <= 50; i++) { const o = Object.create(top); o.depth = i; o['k' + i % 5] = i; top = o }
console.log(top.deep, top.depth, look(top), top.k3);
// Read and written through the same place.
function read(o, k) { return o[k] }
function put(o, k, v) { o[k] = v }
const s1 = new Square(4);
console.log(read(s1, 's'), typeof read(s1, 'area'), read(s1, 'nope'));
put(s1, 'area', () => 99); console.log(s1.describe(), s1.hasOwnProperty('area'));
put(Shape.prototype, 'late', 'here'); console.log(read(s1, 'late'), new Shape(1).late);
delete s1.area; console.log(s1.describe());
const { describe, ...rest } = new Square(7); console.log(typeof describe, rest);
console.log({ ...new Square(8) }, Object.assign({}, new Square(9)));
const cl = new Square(10); const same = [cl, new Square(10)].map((x) => x.area === Square.prototype.area); console.log(same.join());
try { new Square(1).missing() } catch (e) { console.log(e.name, e.message) }
try { null instanceof 5 } catch (e) { console.log(e.name, e.message) }
try { ({}) instanceof (() => 1) } catch (e) { console.log(e.name, e.message) }
Square.prototype = 5;
try { ({}) instanceof Square } catch (e) { console.log(e.name, e.message) }
const odd = new Square(2); console.log(odd instanceof Shape, odd.s, Object.keys(odd).join(), odd.area);
