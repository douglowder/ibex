// Lists of what is in a `Map` or a `Set`: every kind of entry, tables with gaps, iterators that are partly used up.
const show = x => x === undefined ? 'undefined' : typeof x === 'number' && Object.is(x, -0) ? '-0' : typeof x === 'number' ? String(x) : Array.isArray(x) ? '[' + Array.from(x, show).join(' ') + ']' : typeof x === 'object' && x ? '{' + Object.keys(x).join() + '}' : typeof x === 'function' ? 'fn' : JSON.stringify(x);
let n = 0, h = 7;
const add = x => { const t = show(x); n++; for (let i = 0; i < t.length; i++) h = Math.imul(h, 31) + t.charCodeAt(i) | 0; return t; };
const kinds = {
  ints: i => i * 3, halves: i => i / 2, big: i => i * 1e10, signed: i => i % 2 ? -i : i, names: i => 'k' + i, letters: i => String.fromCharCode(97 + i % 26),
  objects: i => ({ ['p' + i % 3]: i }), mixed: i => [i, 'm' + i, i / 3, null, undefined, true, { i }, NaN][i % 8], functions: i => () => i, lists: i => [i, i + 1],
};
// As they come from a table: all there, some gone at the front, in the middle, at the end, nearly all, all, and grown since.
const shapes = [
  (add, del, n) => { for (let i = 0; i < n; i++) add(i); },
  (add, del, n) => { for (let i = 0; i < n; i++) add(i); for (let i = 0; i < n / 3; i++) del(i); },
  (add, del, n) => { for (let i = 0; i < n; i++) add(i); for (let i = 1; i < n; i += 2) del(i); },
  (add, del, n) => { for (let i = 0; i < n; i++) add(i); for (let i = n >> 1; i < n; i++) del(i); },
  (add, del, n) => { for (let i = 0; i < n; i++) add(i); for (let i = 0; i < n - 1; i++) del(i); },
  (add, del, n) => { for (let i = 0; i < n; i++) add(i); for (let i = 0; i < n; i++) del(i); },
  (add, del, n) => { for (let i = 0; i < n; i++) { add(i); if (i > 2) del(i - 3); } add(n); add(n + 1); },
];
const all = [];
for (const [kind, make] of Object.entries(kinds)) for (const fill of shapes) for (const size of [0, 1, 3, 9, 70]) {
  const s = new Set(), m = new Map(), keys = [];
  const key = i => keys[i] ??= make(i);
  fill(i => { s.add(key(i)); m.set(key(i), i); }, i => { s.delete(key(i)); m.delete(key(i)); }, size);
  all.push([kind, s, m]);
}
for (const [kind, s, m] of all) {
  add([...s]); add([...s, 'end']); add(['begin', ...s, 5]); add([...s.values()]); add([...s.keys()]); add([...s.entries()]);
  add([...m]); add([...m.keys()]); add([...m.values()]); add([...m.entries(), 1]); add(Array.from(s)); add(Array.from(m)); add(Array.from(m.values()));
  add([...s, ...m.keys(), ...s]); add(Array.from(m, ([k, v]) => v)); add(Array.of(...s)); add([].concat(...m)); add((function (...a) { return a; })(...s)); add([...new Set([...s, ...s])].length);
  const it = s.values(), pairs = m.entries();
  it.next(); pairs.next(); pairs.next();
  add([...it]); add([...it]); add(it.next().done); add([...pairs]); add(pairs.next().done);
}
console.log(n, h);
// One kind at a time, so that each has a type of its own.
const ints = new Set([3, 1, 2]), halves = new Set([0.5, 1, -0]), names = new Set(['a', 'bc', '']), objects = new Set([{ a: 1 }, { b: 2 }]);
const byName = new Map([['x', 1], ['y', 2]]), byNumber = new Map([[1, 'one'], [2, 'two']]), nested = new Map([['s', new Set([1])], ['t', new Set()]]);
console.log([...ints].map(x => x + 1).join(), [...halves].map(x => 1 / x).join(), [...names].join('|'), [...objects].map(o => Object.keys(o)).join());
console.log([...ints].sort((a, b) => a - b).join(), Math.max(...ints), Math.min(...halves), [...byName].map(([k, v]) => k + v).join(), [...byName.values()].reduce((a, b) => a + b, 0), [...byNumber.keys()].join());
console.log([...nested.values()].map(s => [...s].length).join(), [...[...nested.keys()].join('')].length, [...byNumber.entries()].reverse().map(p => p.join('=')).join());
// Growing, and losing some, while an iterator is under way.
const s = new Set([1, 2, 3, 4, 5, 6, 7, 8]), it = s.values();
it.next(); it.next();
for (let i = 9; i < 100; i++) s.add(i);
s.delete(1); s.delete(4); s.delete(50);
for (let i = 100; i < 300; i++) s.add(i);
console.log([...it].length, [...it].length, [...s].length, [...s].slice(0, 5).join());
const m = new Map([[1, 1], [2, 2]]), mit = m.keys();
mit.next(); m.clear(); m.set(7, 7); m.set(8, 8);
console.log([...mit].join());
// What isn't there.
const maybe = [new Set([1, 2]), undefined, null, new Map([[1, 2]]), 5, 'text', [1, , 3], { a: 1 }];
for (const x of maybe) { try { console.log(show([...x])); } catch (e) { console.log(e.name + ': ' + e.message); } }
for (const x of maybe) { try { console.log(show(Array.from(x))); } catch (e) { console.log(e.name + ': ' + e.message); } }
for (const x of maybe) { try { console.log(Math.max(...x)); } catch (e) { console.log(e.name + ': ' + e.message); } }
const sets = [new Set([1]), new Set([2, 3])], lists = [[1], [2, 3]], maps = [new Map([['a', 1]])];
for (const i of [0, 1, 2]) {
  try { console.log([...sets[i]].join(), [...lists[i], 9].join()); } catch (e) { console.log(e.name + ': ' + e.message); }
  try { console.log([0, ...lists[i]].join(), Math.max(...lists[i])); } catch (e) { console.log(e.name + ': ' + e.message); }
  try { console.log([...maps[i].values()].join(), [...maps[i]].length); } catch (e) { console.log(e.name + ': ' + e.message); }
}
let none;
try { console.log([...none]); } catch (e) { console.log(e.name + ': ' + e.message); }
try { console.log(Math.max(...none)); } catch (e) { console.log(e.name + ': ' + e.message); }
// Many, so that some collections happen in between.
let sum = 0;
for (let r = 0; r < 30; r++) { const m = new Map(); for (let i = 0; i < 150; i++) m.set('k' + i, { i }); const a = [...m], b = [...m.values()]; sum += a.length + a[149][1].i + b[7].i + a[70][0].length; }
console.log(sum);
