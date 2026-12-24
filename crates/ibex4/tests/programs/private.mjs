// Private names: fields, methods, accessors, static ones, and what isn't an object of the class.
const t = (n, f) => { try { console.log(n, f()); } catch (e) { console.log(n, e.name + ': ' + e.message); } };
class Counter {
  #n = 0; #step; #log = [];
  constructor(step = 1) { this.#step = step; }
  tick() { this.#n += this.#step; this.#log.push(this.#n); return this; }
  get value() { return this.#n; }
  set value(v) { this.#n = v; }
  get log() { return this.#log.join('|'); }
  static sum(...cs) { let s = 0; for (const c of cs) s += c.#n; return s; }
  static is(o) { return typeof o === 'object' && o !== null && #n in o; }
  same(other) { return this.#n === other.#n; }
}
const a = new Counter(), b = new Counter(5);
a.tick().tick(); b.tick(); b.value++; b.value *= 2;
console.log(a.value, b.value, a.log, b.log, Counter.sum(a, b), Counter.is(a), Counter.is({}), Counter.is(null), Counter.is([1]));
console.log(a, JSON.stringify(a), Object.keys(a).length, a['#n'], '#n' in a, Object.hasOwn(a, '#n'), a.same(b), a.same(a));
a['#n'] = 'ordinary'; console.log(a, a['#n'], a.value, Object.keys(a).join(), { ...a }, Object.assign({}, b));
for (const k in a) console.log('key', k);
t('same', () => a.same({}));
// Every way of assigning.
class Ways {
  #a = 1; #b = null; #o = { x: 1 }; #list = [1, 2, 3];
  run() {
    this.#a++; ++this.#a; this.#a--; this.#a **= 3; this.#a ||= 9; this.#b ??= 'set'; this.#b &&= this.#b + '!';
    [this.#a, this.#list[0]] = [this.#a + 1, this.#a]; ({ x: this.#o.x, y: this.#o.y = 7 } = { x: 5 });
    for (this.#a of [10, 20, 30]); this.#list[1] += this.#a;
    return [this.#a, this.#b, this.#o, this.#list];
  }
  chain(o) { return [o?.#a, o?.#o.x, o?.#list?.[2], o?.#o?.nope?.deep]; }
  late() { return () => { this.#a += 1; return () => this.#a; }; }
}
const w = new Ways(); console.log(w.run(), w.chain(w), w.chain(undefined), w.chain(null), w.late()()(), w.late()()());
t('chain', () => w.chain({}));
// Methods and accessors.
class Temp {
  #c = 20;
  #round(x, d = 1) { return Number(x.toFixed(d)); }
  get #f() { return this.#round(this.#c * 9 / 5 + 32); }
  set #f(v) { this.#c = this.#round((v - 32) * 5 / 9); }
  get #ro() { return 'ro'; }
  set #wo(v) { this.#c = v; }
  async #soon() { return this.#c; }
  *#each() { for (let i = 0; i < 3; i++) yield this.#c + i; }
  heat(f) { this.#f = f; this.#f += 10; return [this.#c, this.#f]; }
  parts() { return [...this.#each()]; }
  soon() { return this.#soon(); }
  bad(k) { switch (k) { case 0: this.#ro = 1; break; case 1: return this.#wo; case 2: this.#round = 1; break; case 3: this.#wo = 5; return this.#c; case 4: return this.#round.name; } }
  static call(o) { return o.#round(1.26); } static get(o) { return o.#f; } static set(o, v) { o.#f = v; return o.#c; } static has(o) { return #round in o; } static hasF(o) { return #f in o; }
}
const h = new Temp(); console.log(h.heat(100), h.parts(), await h.soon());
for (let i = 0; i < 5; i++) t('bad' + i, () => h.bad(i));
for (const o of [h, {}, null, undefined, 5, 'x', [1], Temp, () => 1, a]) {
  t('call', () => Temp.call(o)); t('get', () => Temp.get(o)); t('set', () => Temp.set(o, 212));
  if (o !== null && typeof o === 'object') { t('has', () => Temp.has(o)); t('hasF', () => Temp.hasF(o)); }
}
t('in 5', () => Counter.is(5)); 
// Parent and child with the same name.
class P { #x = 'p'; #y = 1; px() { return this.#x + this.#y++; } static p(o) { return o.#x; } }
class Q extends P { #x = 'q'; #z; constructor(z) { super(); this.#z = z; } qx() { return this.#x + this.#z + this.px(); } static q(o) { return o.#x; } }
const q = new Q(3); console.log(q.qx(), q.qx(), P.p(q), Q.q(q), q); t('Q.q', () => Q.q(new P()));
// Static ones.
class Ids {
  static #next = 1; static #all = new Map(); static #make(p) { return p + Ids.#next++; } static get #count() { return Ids.#all.size; }
  static create(p) { const id = this.#make(p); Ids.#all.set(id, p); return id; }
  static report() { return [Ids.#count, [...Ids.#all.keys()].join(), Ids.#next]; }
  static peek(o) { return o.#next; } static poke(o) { o.#next = 100; return o.#next; } static make(o) { return o.#make('z'); } static count(o) { return o.#count; }
  static has(o) { return [#next in o, #make in o, #count in o].join(); }
}
Ids.create('a'); Ids.create('b'); console.log(Ids.report(), Object.keys(Ids), Ids);
class Sub extends Ids {} t('sub', () => Sub.create('c'));
for (const o of [Ids, Sub, {}, null, undefined, 7]) { t('peek', () => Ids.peek(o)); t('make', () => Ids.make(o)); t('count', () => Ids.count(o)); if (o && o !== 7) t('has', () => Ids.has(o)); }
t('poke', () => Ids.poke(Ids)); t('poke', () => Ids.poke(Sub)); t('poke', () => Ids.poke(null));
// Frozen, and many ordinary properties.
class Ice { #x = 1; y = 2; constructor() { Object.freeze(this); } melt() { this.#x++; return this.#x; } drip() { this.y = 3; } }
const ice = new Ice(); console.log(ice.melt(), ice.melt()); t('drip', () => ice.drip());
class Big { #x = 'private'; fill(n) { for (let i = 0; i < n; i++) this['p' + i] = i; this['#x'] = 'public'; return this; } x() { return this.#x + ',' + this['#x']; } set(v) { this.#x = v; return this.x(); } static has(o) { return #x in o; } }
const big = new Big().fill(100); console.log(big.x(), big.set('new'), Object.keys(big).length, big['#x'], Big.has(big), Big.has({ '#x': 1 }));
Object.freeze(big); console.log(big.set('thawed'), Object.keys(big).pop());
// Read before they are there.
class Base { constructor() { t('early', () => this.show()); } show() { return 'base'; } }
class Derived extends Base { #v = 'v'; show() { return this.#v; } static has(o) { return #v in o; } }
console.log(new Derived().show()); class Order { #a = this.look(); #b = 2; look() { try { return this.#b; } catch (e) { return e.message; } } all() { return [this.#a, this.#b]; } } console.log(new Order().all());
class Selfish { #me = this; #id = Selfish.n++; static n = 5; ok() { return this.#me === this && this.#id; } } console.log(new Selfish().ok(), new Selfish().ok());
// Values of different kinds under one name, and objects of several classes.
class V { #v; constructor(v) { this.#v = v; } get() { return this.#v; } set(v) { this.#v = v; return this; } kind() { return typeof this.#v; } }
const vs = [new V(1), new V('s'), new V(null), new V(undefined), new V([1]), new V(2.5), new V({ k: 1 })]; console.log(vs.map((v) => v.get()), vs.map((v) => v.kind()).join(), vs[0].set('x').get(), vs[1].set(-0).get());
class M1 { #k = 1; go() { return this.#k; } } class M2 { #k = 'two'; go() { return this.#k; } } console.log([new M1(), new M2(), new M1()].map((m) => m.go()));
