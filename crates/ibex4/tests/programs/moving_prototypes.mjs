// An object pool: a constructor that returns an object, and a prototype that is null now and then.
let pool = null;
function Tt(a) {
  if (pool !== null && typeof pool.property) { let e = pool; return pool = Tt.prototype = null, e; }
  return pool = Tt.prototype = a ?? Object.create(null), new Tt;
}
const N = 10;
for (let e = 0; e <= N; e++) Tt();
function toFast(t) { return Tt(t) }
const words = { a: 1, b: 2 };
const fast = toFast(words);
console.log(typeof fast, fast === words);
const again = toFast({ c: 3 });
console.log(typeof again);
class St { constructor(name) { this.tokens = []; this.name = name } get size() { return this.tokens.length } }
const s = new St('q'); s.tokens.push(1);
const over = Object.create(s);
console.log(over.size, over.name, over instanceof St, Object.keys(over).length);
over.name = 'z'; console.log(s.name, over.name);
// A getter, a setter and a read-only property on a prototype after instances exist.
function P(x) { this.x = x }
const p1 = new P(1), p2 = new P(2);
p1.y = 1; p2.y = 2;
console.log(p1.y + p2.y);
Object.defineProperty(P.prototype, 'z', { get() { return this.x * 100 }, set(v) { this.x = v }, configurable: true });
const p3 = new P(3);
p3.z = 7; console.log(p3.x, p3.z, Object.keys(p3).join(), p1.z);
for (const p of [p1, p2, p3]) p.z = p.x + 1;
console.log(p1.x, p2.x, p3.x);
Object.defineProperty(P.prototype, 'w', { value: 5, writable: false });
try { p1.w = 6; console.log('no') } catch (e) { console.log(e.name, e.message) }
try { new P(9).w = 6; console.log('no') } catch (e) { console.log(e.name, e.message) }
console.log(p1.w, 'w' in p2);
function fill(o, k, v) { o[k] = v; return o }
for (const k of ['q', 'z', 'q']) console.log(JSON.stringify(fill(new P(4), k, 11)));
Object.freeze(P.prototype);
try { P.prototype.more = 1; console.log('no') } catch (e) { console.log(e.name, e.message) }
try { P.prototype.w = 1; console.log('no') } catch (e) { console.log(e.name, e.message) }
