// Objects whose constructor calls their own methods.
const hide = (x) => [x, "?"].at(0);
const show = (o) => console.log(JSON.stringify(o), Object.keys(o).join());

{
  // The usual case: a method works out some of the properties.
  class Entity {
    constructor(id, x, y, r) { this.id = id; this.x = x; this.y = y; this.r = r; this.updateBounds(); }
    updateBounds() { this.minX = this.x - this.r; this.minY = this.y - this.r; this.maxX = this.x + this.r; this.maxY = this.y + this.r; }
    move(dx, dy) { this.x += dx; this.y += dy; this.updateBounds(); return this; }
  }
  class Unit extends Entity { constructor(id, x, y) { super(id, x, y, 1.5); this.hp = 100; } }
  class Wall extends Entity { updateBounds() { super.updateBounds(); this.minX -= 1; this.area = (this.maxX - this.minX) * (this.maxY - this.minY); } }
  const all = [new Entity("e", 1, 2, 3), new Unit("u", 5, 6), new Wall("w", 0, 0, 10), { minX: 1, minY: 2, maxX: 3, maxY: 4 }];
  for (const o of all) show(o);
  let sum = 0;
  for (const o of all) sum += o.minX * 2 + o.minY + o.maxX + o.maxY;
  console.log(sum, all[0].move(1, 1).minX, all[1].move(2, 2).maxY, all[2].move(1, 0).area);
}
{
  // The derived class's method looks at a property that isn't there yet.
  class A { constructor() { this.a = 1; this.init(); this.z = 9; } init() { this.b = 2; } }
  class B extends A { constructor() { super(); this.c = 3; } init() { this.b = this.c === undefined ? "none" : "some"; this.c = 0; } }
  show(new A()); show(new B());
  const b = new B(); b.init(); show(b);
}
{
  // Only some objects get one, and what comes after it.
  class A { constructor(n) { this.n = n; this.fill(n); this.end = 1; } fill(n) { if (n > 1) this.big = n; this.after = -n; } }
  for (const n of [1, 2, 3]) show(new A(hide(n)));
  // It may leave early.
  class B { constructor(n) { this.n = n; this.fill(n); this.end = 1; } fill(n) { if (n > 1) return; this.after = -n; } }
  for (const n of [1, 2]) { const b = new B(hide(n)); show(b); console.log(b.after, "after" in b, b.end); }
}
{
  // The method lets others see the object, by its result or in other ways.
  const seen = [];
  class A { constructor() { this.a = 1; const me = this.itself(); seen.push(me, me.b); this.b = 2; } itself() { return this; } }
  class B { constructor() { this.a = 1; this.tell(); this.b = 2; } tell() { seen.push(this.b, Object.keys(this).length); note(this); } }
  const note = (o) => seen.push(o.b === undefined);
  new A(); new B();
  console.log(JSON.stringify(seen));
  class C { constructor() { this.a = 1; this.set(5).b = 7; this.c = 3; } set(x) { this.x = x; return this; } }
  show(new C());
  class D { constructor() { this.set(5); this.c = 3; } set(x) { this.x = x; return this; } }
  show(new D()); show(new D().set(6));
}
{
  // The method isn't the class's, or not always.
  class A { constructor(f) { this.a = 1; if (f) this.fill = f; this.fill(); } fill() { this.b = 2; } }
  show(new A()); 
  const x = new A(function () { this.other = 1; }); console.log(x.b, x.other, Object.keys(x).join());
  class B { constructor() { this.a = 1; this.fill(); } fill() { this.b = 2; } }
  const first = new B();
  B.prototype.fill = function () { this.c = 3; };
  const second = new B();
  console.log(first.b, first.c, second.b, second.c, Object.keys(second).join());
  class C { fill = () => { this.b = 2; }; constructor() { this.a = 1; this.fill(); } }
  console.log(new C().b);
  class D { constructor() { this.a = 1; this.fill(); } get fill() { return () => { this.b = 4; }; } }
  console.log(new D().b);
}
{
  // Methods that call methods, also themselves, private ones, and one that throws.
  class A {
    #p = 1; #q;
    constructor(n) { this.n = n; this.#one(); this.z = this.total(); }
    #one() { this.#q = this.#p + 1; this.two(this.#q); }
    two(q) { this.q = q; this.three(); }
    three() { this.t = this.q * 2; }
    total() { return this.t + this.#q; }
  }
  show(new A(1));
  class R { constructor(n) { this.n = n; this.down(n); this.end = true; } down(n) { if (n > 0) this.down(n - 1); this["d" + n] = n; } }
  show(new R(hide(2)));
  class T { constructor(n) { this.n = n; this.check(); this.fine = true; } check() { if (this.n < 0) throw new RangeError("below"); this.checked = true; } }
  try { new T(hide(-1)); } catch (e) { console.log(e.message); }
  show(new T(hide(1)));
}
{
  // Deleted, frozen, listed, copied.
  class A { constructor() { this.a = 1; this.fill(); this.c = 3; } fill() { this.b = 2; } drop() { delete this.b; return this; } }
  const x = new A(); x.drop(); show(x); x.fill(); show(x); show({ ...new A() }); show(Object.assign({}, new A().drop()));
  console.log(x.b, new A().b, "b" in new A().drop());
}
{
  // A reader made before the property is there.
  class A { constructor() { this.read = () => this.v; this.fill(); } fill() { this.first = this.read(); this.v = 1; this.second = this.read(); } }
  const a = new A(); console.log(a.first, a.second, a.v);
}
