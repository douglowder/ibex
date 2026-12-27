// Prototypes and accessors, symbols, iteration and conversions.
function Range(a, b) { this.a = a; this.b = b }
Range.prototype[Symbol.iterator] = function* () { for (let i = this.a; i < this.b; i++) yield i };
Range.prototype.toString = function () { return this.a + '..' + this.b };
Object.defineProperty(Range.prototype, 'size', { get: function () { return this.b - this.a } });
const r = new Range(2, 5);
console.log([...r], `${r}`, r + '', r.size, Math.max(...r), Array.from(r, (x) => x * 2));
for (const x of new Range(0, 2)) console.log(x);
const [first, ...others] = r; console.log(first, others);
function Money(v) { this.v = v }
Money.prototype.valueOf = function () { return this.v };
console.log(new Money(4) + 1, new Money(4) > new Money(3), new Money(2) * 3, `${new Money(6)}`);
Money.prototype.toJSON = function (k) { return '$' + this.v + k };
console.log(JSON.stringify({ m: new Money(1), l: [new Money(2)] }), JSON.stringify(new Money(3)));
const sym = Symbol('s');
Money.prototype[sym] = 'secret'; console.log(new Money(1)[sym], sym in new Money(1), Object.keys(Money.prototype).join());
class Tagged { get [Symbol.toStringTag]() { return 'Tag' } }
console.log(String(Object.create(Tagged.prototype)), Object.prototype.toString.call(new Tagged()));
const m = new Map(); const k1 = new Money(1); m.set(k1, 'x'); console.log(m.get(k1), m.get(new Money(1)));
class Acc { #p = 1; get p() { return this.#p } static is(o) { return #p in o } }
const fake = Object.create(Acc.prototype);
try { fake.p } catch (e) { console.log(e.name) }
console.log(Acc.is(fake), Acc.is(new Acc()), fake instanceof Acc);
class Meth { #q() { return 5 } run() { return this.#q() } }
const f2 = Object.create(Meth.prototype);
try { console.log(f2.run()) } catch (e) { console.log(e.name) }
console.log(new Meth().run());
const wrapped = Object.create(new Acc()); try { wrapped.p } catch (e) { console.log(e.name) }
async function go() { const o = Object.create({ async v() { return this.x } }); o.x = 5; return await o.v() }
go().then(console.log);
