// `Map` and `Set`, whose lookups and iterators are compiled in line.
const show = (...x) => console.log(...x);

// Keys of every kind, each found again and told apart from its neighbours.
const obj = { a: 1 }, arr = [1], fn = () => 1;
const wide = 'gr\u00fc\u00dfe \u4e16\u754c', piece = (a, b) => a + b;
const keys = [0, -0, 1, -1, 1.5, -1.5, NaN, Infinity, -Infinity, 5e-324, 1e-310, 2 ** 31, 2 ** 32, 2 ** 53, 4294967295,
  '', 'a', '0', '1', 'NaN', 'a longer piece of text', wide, true, false, null, undefined, obj, arr, fn];
const all = new Map();
for (const [i, k] of keys.entries()) all.set(k, i);
show(all.size, keys.map((k) => all.get(k)).join());
show(all.get(+'1'), all.get(String(1)), all.get(0 / 0), all.get(piece('a longer ', 'piece of text')), all.get(piece('gr\u00fc\u00dfe ', '\u4e16\u754c')));
show(all.get({ a: 1 }), all.get([1]), all.has('undefined'), all.has(undefined), all.has('null'), all.has(null));
for (const k of keys) if (!all.delete(k) && !Object.is(k, -0)) show('not there', k);
show(all.size, all.delete('a'), all.has('a'), [...all]);

// Each kind of key alone, so that its type is known.
function ints(n) {
  const m = new Map(), s = new Set();
  for (let i = 0; i < n; i++) { m.set(i * 7919 | 0, i); s.add(-i); }
  let t = 0;
  for (let i = 0; i < n; i++) t += m.get(i * 7919 | 0) + (s.has(-i) ? 1 : 0) + (m.has(i * 7919 + 1) ? 1000 : 0);
  return [t, m.size, s.size];
}
show(ints(0), ints(1), ints(7), ints(8), ints(9), ints(1000), ints(5000));
function doubles(n) {
  const m = new Map();
  for (let i = 0; i < n; i++) m.set(i / 8, i);
  let t = 0;
  for (let i = 0; i < n; i++) t += m.get(i / 8) ?? -1000;
  return [t, m.get(1), m.get(0.125), m.get(-0), m.get(n), m.size];
}
show(doubles(3), doubles(100), doubles(3000));
function texts(n) {
  const m = new Map();
  for (let i = 0; i < n; i++) m.set('key ' + i, i);
  let t = 0;
  for (let i = 0; i < n; i++) t += m.get(`key ${i}`);
  return [t, m.get('key'), m.get('key 1 '), m.get('key ' + n), m.size];
}
show(texts(2), texts(50), texts(3000));
function objects(n) {
  const list = Array.from({ length: n }, (_, i) => ({ i })), m = new Map(), s = new WeakishSet();
  for (const o of list) { m.set(o, o.i); s.add(o); }
  let t = 0;
  for (const o of list) t += m.get(o) + (s.has(o) ? 1 : 0);
  return [t, m.get({ i: 0 }), m.size];
}
class WeakishSet { constructor() { this.s = new Set(); } add(o) { this.s.add(o); return this; } has(o) { return this.s.has(o); } }
show(objects(1), objects(40), objects(2000));
function truths(m, b) { m.set(b, (m.get(b) ?? 0) + 1); return m; }
show([true, false, true, 1 > 2, true].reduce(truths, new Map()));

// Text with the same length and the same end or beginning, in both widths, of every length around a word.
const lengths = new Map();
for (let n = 0; n < 40; n++) for (const c of ['x', 'y', '\u4e16', '\u00e9']) lengths.set(c.repeat(n), `${c}${n}`);
let wrong = 0;
for (let n = 1; n < 40; n++) for (const c of ['x', 'y', '\u4e16', '\u00e9']) {
  if (lengths.get(c.repeat(n - 1) + c) !== `${c}${n}`) wrong++;
  if (lengths.has(c.repeat(n - 1) + 'z') || lengths.has('z' + c.repeat(n - 1))) wrong++;
}
show(lengths.size, wrong, lengths.get(''));

// Taking away and putting back changes the order.
const order = new Map([['a', 1], ['b', 2], ['c', 3]]);
show(order.delete('a'), order.delete('a'), order.set('a', 4).size, [...order.keys()].join(''), order.set('b', 5).get('b'), order);
const churn = new Map();
let left = 0;
for (let i = 0; i < 20000; i++) { churn.set(i % 97, i); if (i % 3 === 0) churn.delete((i * 5) % 97); }
for (const [k, v] of churn) left += k * 3 + v;
show(churn.size, left);
const queue = new Set();
for (let i = 0; i < 3000; i++) { queue.add(i); if (queue.size > 5) { const [first] = queue; queue.delete(first); } }
show([...queue].join(), queue.size);

// Changing a table while going over it.
function during(what) {
  const m = new Map([[1, 'a'], [2, 'b'], [3, 'c'], [4, 'd']]), seen = [];
  for (const [k, v] of m) { seen.push(k + v); if (seen.length > 40) break; what(m, k); }
  return seen.join(' ') + ' | ' + m.size;
}
show(during((m, k) => m.delete(k)));
show(during((m, k) => m.delete(k + 1)));
show(during((m, k) => { m.delete(k); if (k < 6) m.set(k, 'again'); }));
show(during((m, k) => { if (k < 30) m.set(k + 10, 'x'); }));
show(during((m, k) => { if (k === 2) m.clear(); }));
show(during((m, k) => { if (k === 2) { m.clear(); m.set(9, 'z'); m.set(2, 'y'); } }));
show(during((m, k) => { if (k === 1) for (let i = 10; i < 30; i++) m.set(i, ''); if (k === 12) for (let i = 13; i < 29; i++) m.delete(i); }));
function grown() {
  const s = new Set([0]);
  let n = 0;
  for (const x of s) { n += x; if (s.size < 500) { s.add(x * 2 + 1); s.add(x * 2 + 2); } if (x % 3 === 0) s.delete(x); }
  return [n, s.size];
}
show(grown());

// Iterators on their own: several at once, used after their end, moved to another table in between.
const m = new Map([['one', 1], ['two', 2], ['three', 3]]);
const a = m.entries(), b = m.keys(), c = m.values();
show(a.next(), b.next(), c.next(), a.next().value[1]);
for (let i = 0; i < 100; i++) m.set('more ' + i, i);
show(b.next(), c.next(), a.next());
m.delete('three'); m.delete('two');
show(b.next(), c.next());
let count = 0;
while (!a.next().done) count++;
show(count, a.next(), a.next());
m.set('late', 1);
show(a.next(), [...a], [...b].length, [...c].length);
const none = new Map().values();
show(none.next(), none.next(), [...new Set()], [...new Map().entries()]);
const part = new Set([1, 2, 3, 4]).values();
part.next();
show(part, [...part], part.next());
show(m.entries().next(), new Set('hello').entries().next());

// Pairs that are kept, or changed, belong to whoever asked.
const kept = [];
for (const p of new Map([['x', 1], ['y', 2]])) kept.push(p);
kept[0][1] = 10; kept[1].push('more');
show(kept, [...new Set([5, 6]).entries()], Array.from(new Map([[1, 2]]), ([k, v]) => k + v));

// Over arrays.
function sums(list) { let t = 0; for (const [i, x] of list.entries()) t += i * x; for (const i of list.keys()) t += i; for (const x of list.values()) t += x; return t; }
show(sums([]), sums([5]), sums([1, 2, 3.5]), sums(new Float64Array([1, 2, 3])));
const growing = [1, 2, 3], it = growing.values();
show(it.next(), growing.push(4), it.next(), (growing.length = 2), it.next(), growing.push(9, 9), it.next());
for (const [i, x] of growing.entries()) if (i < 6) growing.push(x * 2);
show(growing);
for (const [i, x] of [1, , 3].entries()) show(i, x);

// In generators and async functions, where iterators outlive a call.
function* pairs(m) { for (const [k, v] of m) { const got = yield k + v; if (got) m.set(got, '!'); } }
const g = pairs(new Map([['p', 1], ['q', 2]]));
show(g.next(), g.next('r'), g.next(), g.next());
async function slowly(s) { let t = 0; for (const x of s) { t += await x; if (x < 4) s.add(x + 2); } return t; }
show(await slowly(new Set([1, 2])));

// Leaving early, and exceptions from inside.
function first(s, f) { try { for (const x of s) if (f(x)) return x; } catch (e) { return e.message; } return 'none'; }
show(first(new Set([1, 2, 3]), (x) => x > 1), first(new Set([1]), (x) => x > 1), first(new Set([1]), () => { throw new Error('no'); }));

// The same code for a `Map` and a `Set`, or for tables and arrays.
const either = (x) => { let n = 0; for (const y of x) n += Array.isArray(y) ? y[1] : y; return n + (x.size ?? x.length); };
show(either(new Set([1, 2])), either(new Map([[1, 5]])), either([7, 8]));
const asks = (x, k) => [x.has(k), x.size, x.delete(k), x.size];
show(asks(new Set(['k', 'l']), 'k'), asks(new Map([['k', 1]]), 'l'));

// A table that is reached only through its entries' owner, while many others come and go.
let live = 0;
for (let r = 0; r < 200; r++) {
  const inner = new Map();
  for (let i = 0; i < 40; i++) inner.set('n' + (i * r) % 31, { r, text: 'v' + i });
  for (const [k, { text }] of inner) live += k.length * text.length;
}
show(live);
