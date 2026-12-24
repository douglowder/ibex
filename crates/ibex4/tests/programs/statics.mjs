class J { static make(x) { return 'J' + x; } static twice() { return this.make(2); } }
class K extends J { static make(x) { return 'K' + x; } }
class L extends J {}
const list = [J, K, L];
for (const c of list) console.log(c.make(1), c.twice());
let k = 'ma'; k += 'ke';
for (const c of list) console.log(c[k](3));
console.log(K.twice(), L.make(7));
J.extra = 4;
console.log(L.extra, list.map((c) => c.extra).join());
class G { static get size() { return 1; } static set size(x) { console.log('set', x); } static plain() { return 'p'; } }
class H extends G { static get size() { return 2 + super.size; } }
for (const c of [G, H]) { console.log(c.size, c.plain()); try { c.size = 5; } catch (e) { console.log(e.name); } }
class E1 extends Error { static of(m) { return new E1(m); } }
class E2 extends E1 {}
console.log(E1.of('one').message, E2.of("two") instanceof E1, [E1, E2, G, H, J, K]);
J.make = (x) => 'replaced ' + x;
for (const c of list) console.log(c.make(1), Object.keys(c), 'make' in c, c.hasOwnProperty('make'));
class A { m() { return 'm' + this.n; } n = 1; get g() { return 'g' + this.n; } }
class B extends A { m2() { return 'm2'; } }
let key = 'm';
for (const x of [new A(), new B()]) console.log(x[key](), x[key + '2']?.(), x['g' + key.slice(1)], (key + '2') in x);
