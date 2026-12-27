// Plain functions as classes.
function Point(x, y) { this.x = x; this.y = y }
Point.prototype.len = function () { return Math.hypot(this.x, this.y) };
Point.prototype.add = function (o) { return new Point(this.x + o.x, this.y + o.y) };
const p = new Point(3, 4), q = p.add(new Point(1, 1));
console.log(p.len(), q.len(), p instanceof Point, q.constructor === Point, Object.keys(q).join());
console.log(p, q, Point.prototype);
function Animal(name) { this.name = name }
Animal.prototype.speak = function () { return this.name + ' makes a noise' };
Animal.prototype.kind = 'animal';
function Dog(name, tricks) { Animal.call(this, name); this.tricks = tricks }
Dog.prototype = Object.create(Animal.prototype);
Dog.prototype.constructor = Dog;
Dog.prototype.speak = function () { return Animal.prototype.speak.call(this) + ': woof' };
const all = [new Animal('cat'), new Dog('rex', ['sit'])];
for (const a of all) console.log(a.speak(), a.kind, a instanceof Animal, a instanceof Dog, a.constructor === Dog, a.constructor === Animal);
for (const k in all[1]) console.log(k, all[1].hasOwnProperty(k), Object.hasOwn(all[1], k));
console.log(all, JSON.stringify(all));
function Other(v) { if (v) return { v }; this.w = 1 }
Other.prototype.m = function () { return 'm' + this.w };
const o1 = new Other(5), o2 = new Other(0);
console.log(o1.v, o1 instanceof Other, o2.w, o2 instanceof Other, typeof o1.m, o2.m());
function Ret() { this.a = 1; return 7 }
console.log(new Ret().a);
function Empty() { }
const e1 = new Empty(), e2 = new Empty();
Empty.prototype.late = 'yes';
console.log(e1.late, e2.late, e1 instanceof Empty);
Empty.prototype = { fresh: true };
const e3 = new Empty();
console.log(e3.fresh, e3.late, e1.fresh, e1 instanceof Empty, e3 instanceof Empty, e3.constructor === Object);
