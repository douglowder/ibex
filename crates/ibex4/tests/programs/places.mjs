// A setter that gives another object a property of the same name, called where objects of other kinds get that property.
const pool = Array.from({ length: 40 }, (_, i) => (i % 2 ? { a: i } : { a: i, b: 1 })); let calls = 0;
class P { constructor(a) { this.a = a; } set v(x) { calls++; const o = pool[calls % pool.length]; o.v = x; } }
class Q extends P { constructor(a) { super(a); this.q = 1; } }
const list = [new P(1), { a: 1 }, new P(2), { a: 2, c: 3 }, new Q(4), new P(3), { b: 2 }, new Q(5), Object.assign({}, { z: 1 })];
const put = (o, x) => { o.v = x; };
for (let r = 0; r < 3; r++) for (const o of list) { put(o, r * 10); console.log(calls, JSON.stringify(o), Object.keys(o).join(), o instanceof P, 'v' in o, Object.hasOwn(o, 'v')); }
console.log(JSON.stringify(pool.slice(0, 20)));
const key = ['v', 'w'][list.length % 2 ? 0 : 1]; for (const o of [new P(1), { a: 1 }, new P(2), new P(3), new Q(1), new Q(2)]) { o[key] = 5; console.log(calls, JSON.stringify(o)); }
