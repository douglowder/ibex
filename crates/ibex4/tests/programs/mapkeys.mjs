// Numbers with fractions, huge and negative ones, similar names and objects as keys.

const count = (keys) => { const m = new Map(); for (const k of keys) m.set(k, (m.get(k) ?? 0) + 1); let s = 0; for (const k of keys) s += m.get(k); return m.size + s; };
const n = 2000, make = (f) => Array.from({ length: n }, (_, i) => f(i));
const lists = { whole: make((i) => i), halves: make((i) => i + 0.5), big: make((i) => i * 2 ** 33), tenths: make((i) => i / 10), negative: make((i) => -i), names: make((i) => 'pkg-' + i), long: make((i) => 'some-longer-name-' + i), pairs: make((i) => (i % 50) + ',' + (i / 50 | 0)), objects: make((i) => ({ i })) };
console.log('whole', count(lists.whole));
console.log('halves', count(lists.halves));
console.log('big', count(lists.big));
console.log('tenths', count(lists.tenths));
console.log('negative', count(lists.negative));
console.log('names', count(lists.names));
console.log('long', count(lists.long));
console.log('pairs', count(lists.pairs));
console.log('objects', count(lists.objects));
// Keys that are a number or a long text that has just been put together.
{ const m = new Map(), s = new Set(), long = (i) => 'a text that is put together from ' + 'x'.repeat(30 + i), key = (i) => (i % 3 ? long(i) : i); for (let r = 0; r < 2; r++) for (let i = 0; i < 40; i++) { m.set(key(i), (m.get(key(i)) ?? 0) + i); s.add(key(i)); } console.log(m.size, s.size, m.get(long(7)), m.get(9), s.has(long(8)), s.has(long(9)), m.delete(long(10)), m.has(key(10)), [...m.keys()].filter((k) => typeof k === 'number').length); }
