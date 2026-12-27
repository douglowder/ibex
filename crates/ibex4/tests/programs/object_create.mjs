// Object.create
const base = { hello() { return 'hello ' + this.who }, who: 'base', list: [1] };
const a = Object.create(base);
console.log(a.hello(), a.who, 'who' in a, a.hasOwnProperty('who'), Object.keys(a).length);
a.who = 'a';
console.log(a.hello(), base.hello(), a.hasOwnProperty('who'), Object.keys(a).join());
const b = Object.create(a);
b.more = 1;
console.log(b.hello(), b.list === base.list, b.more, a.more);
base.added = 'late';
console.log(a.added, b.added);
for (const k in b) console.log(k);
console.log(b, a, base);
const n = Object.create(null);
n.x = 1; console.log(n.x, 'toString' in n, n);
const m = Object.create(n);
m.y = 2; console.log(m.x, m.y, m.toString, 'x' in m, Object.keys(m).join());
class C { constructor() { this.f = 1 } get g() { return this.f + 1 } set s(v) { this.f = v } m() { return this.f } }
const c = Object.create(C.prototype);
console.log(c instanceof C, c.g, c.f, c.m());
c.s = 5; console.log(c.f, c.g, c.m(), Object.keys(c).join(), c);
for (const bad of [undefined, 1, 'x', true]) try { Object.create(bad); console.log('no') } catch (e) { console.log(e.name, e.message) }
const ro = Object.freeze({ z: 1 }), u = Object.create(ro);
try { u.z = 2; console.log('no') } catch (e) { console.log(e.name, e.message) }
console.log(u.z, Object.keys(u).length);
function make(p, v) { const o = Object.create(p); o.v = v; return o }
const l = [make(base, 1), make(C.prototype, 2), make(a, 3)];
console.log(l.map((o) => o.v + ' ' + o.who + ' ' + (o instanceof C)).join('; '));
