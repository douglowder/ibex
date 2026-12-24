// Looking something up, then doing something about it, while the collection may have changed in between.
function count(words) { const m = new Map(); for (const w of words) { const n = m.get(w); m.set(w, n === undefined ? 1 : n + 1); } return m; }
const words = []; for (let i = 0; i < 300; i++) words.push('w' + (i * 7 % 41) + (i % 3 ? '' : '-long-enough-to-be-joined-' + i % 5));
const c = count(words); let text = ''; for (const [k, v] of c) text += k + ':' + v + ' '; console.log(c.size, text);

// Keys: every kind, and ones that only look different.
const m = new Map(), o = {}, f = () => 1;
for (const k of [0, -0, 1, 1.5, NaN, 'a', 'NaN', '1', null, undefined, true, false, o, f, 2 ** 31, -1e300, 'é', '日本']) m.set(k, k === f ? 'a function' : String(k));
console.log(m.size, m.get(0), m.get(-0), m.get(1), m.get(3 / 2), m.get(0 / 0), m.get('a'), m.get('1'), m.get(null), m.get(undefined), m.get(true), m.get(o) === String({}), m.get(f), m.get(2147483648), m.get(-1e300), m.get('\u00e9'), m.get('日' + '本'), m.get({}), m.get('b'));
for (const k of [1.0, '1', 1e0, 10 / 10]) console.log(m.has(k), m.get(k));

// What was found moves when the collection grows, and goes when it's removed.
function grow(m, k) { const a = m.get(k); for (let i = 0; i < 100; i++) m.set('g' + i, i); m.set(k, a + 1); return m.get(k); }
function drop(m, k) { const a = m.get(k); m.delete(k); const b = m.get(k); m.set(k, 5); return [a, b, m.get(k), m.size].join(); }
function wipe(m, k) { const a = m.has(k); m.clear(); const b = m.has(k); m.set(k, 6); return [a, b, m.get(k), m.size].join(); }
function two(m, n, k) { m.set(k, 1); n.set(k, 2); const a = m.get(k); n.delete(k); return [a, m.get(k), n.get(k), m.has(k)].join(); }
{ const a = new Map([['k', 1]]), b = new Map([['k', 10]]); console.log(grow(a, 'k'), a.size, drop(a, 'k'), wipe(a, 'k')); console.log(two(a, b, 'k'), two(a, a, 'k')); }
function through(m, k, g) { const a = m.get(k); g(m); const b = m.get(k); m.set(k, (b ?? 0) + 1); return [a, b, m.get(k)].join(); }
{ const a = new Map([['k', 1]]); console.log(through(a, 'k', (m) => m.set('k', 50)), through(a, 'k', (m) => m.delete('k')), through(a, 'k', (m) => m.clear()), through(a, 'k', () => 0)); }
// The value itself changes the collection.
{ const a = new Map([['k', 1]]); a.set('k', (a.delete('k'), a.set('z', 1), 7)); console.log([...a].join('|')); a.set('n', a.size + (a.set('n', 1), a.get('n'))); console.log([...a].join('|')); }

// In a loop: the same question again, with and without a change.
function same(m, k) { let s = 0; for (let i = 0; i < 10; i++) s += m.get(k); return s; }
function moving(m, k) { let s = 0; for (let i = 0; i < 10; i++) { s += m.get(k); if (i === 4) m.set(k, 100); if (i === 7) m.delete(k); if (!m.has(k)) break; } return s; }
{ const a = new Map([['k', 3]]); console.log(same(a, 'k'), moving(a, 'k'), a.size); }

// Sets, values that need the collector, and going through one that changes on the way.
const s = new Set([3, 1, 2]); for (const x of s) { if (x < 10) s.add(x * 4); if (x === 1) s.delete(2); } console.log([...s].join(), s.has(2), s.has(12));
const boxes = new Map(); for (let r = 0; r < 30; r++) for (let i = 0; i < 100; i++) { const b = boxes.get(i); if (b) boxes.set(i, { n: b.n + 1, was: [b.n] }); else boxes.set(i, { n: 0, was: [] }); }
let sum = 0; for (const b of boxes.values()) sum += b.n + b.was[0]; console.log(sum);
const nested = new Map(); for (let i = 0; i < 200; i++) { const k = 'g' + i % 13; if (!nested.has(k)) nested.set(k, new Map()); const g = nested.get(k); g.set(i % 3, (g.get(i % 3) || 0) + i); }
console.log([...nested].map(([k, g]) => k + '=' + [...g].join('/')).join(' '));
let keys = ''; const e = new Map([[1, 'a'], [2, 'b']]); e.forEach((v, k) => { keys += k + v; if (k < 5) e.set(k + 2, v + k); }); console.log(keys, e.size);
// Pairs that the runtime makes, seen by compiled code: spread, collected, and with either half an object.
{
  const a = new Map([['x', { n: 1 }], ['y', { n: 2 }]]), b = new Map([[{ n: 3 }, 0.5], [{ n: 4 }, 1.5]]);
  let s = 0; for (const [k, v] of [...a]) s += k.length * v.n; for (const p of [...b, ...b]) s += p[0].n * p[1];
  for (const p of new Set(a)) s += p[1].n * 100; for (const p of new Set(b)) s += p[0].n * 1000;
  for (const [k, v] of Array.from(a)) s += v.n * 1e4; const [first, ...others] = a; s += first[1].n * 1e5 + others[0][1].n * 1e6;
  console.log(s, Math.max(...new Map([[1, 2]]).keys()), Object.fromEntries(a).y.n);
}
{ const [a, , ...rest] = new Set([1, 2, 3, 4]), [x, y, z, ...none] = new Set([1]), [p, ...q] = new Map([[1, 'a'], [2, 'b']]).values(); console.log(a, rest, x, y, z, none, p, q); }
