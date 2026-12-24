// Tables that grow, and spreading what goes over them.
let seed = 5;
const random = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;
const show = (...a) => console.log(a.map((x) => JSON.stringify(x)).join(' '));
const keys = [(i) => i, (i) => 'k' + i, (i) => i / 2 - 50, (i) => (i % 3 ? 'long key number ' + i : i), (i) => [null, undefined, true, NaN, '', 'x', 'é' + i][i % 7], (i) => 2 ** (i % 60) * (i % 5)];
for (const key of keys) for (const n of [0, 1, 7, 8, 9, 40, 300]) {
  const m = new Map(), s = new Set(), model = [];
  for (let i = 0; i < n; i++) {
    const k = key(random(n)), gone = key(random(n));
    m.set(k, i); s.add(k); if (!model.some((x) => Object.is(x[0], k))) model.push([k, i]); else model.find((x) => Object.is(x[0], k))[1] = i;
    if (i % 5 === 0) { const a = m.delete(gone), b = s.delete(gone), at = model.findIndex((x) => Object.is(x[0], gone)); if (a !== b || a !== at >= 0) show('delete', i); if (at >= 0) model.splice(at, 1); }
  }
  const text = (a) => JSON.stringify(a.map((x) => (x === undefined ? 'undefined' : x !== x ? 'NaN' : x)));
  const ks = model.map((x) => x[0]), vs = model.map((x) => x[1]);
  if (text([...m.keys()]) !== text(ks) || text([...m.values()]) !== text(vs) || text([...s]) !== text(ks) || text([...s.values()]) !== text(ks) || text([...m].flat()) !== text(model.flat()) || text([...m.entries()].map((x) => x[1])) !== text(vs) || text([...s.entries()].map((x) => x[1])) !== text(ks)) show('different', n);
  if (text(Array.from(m.keys())) !== text(ks) || text(Array.from(s, (x) => x)) !== text(ks) || m.size !== ks.length || s.size !== ks.length || !ks.every((k, i) => m.get(k) === vs[i] && s.has(k))) show('different too', n);
  const it = m.values(); it.next(); it.next(); const rest = [0, ...it, 1]; if (text(rest) !== text([0, ...vs.slice(2), 1]) || !it.next().done) show('rest', n);
  const late = m.keys(); late.next(); for (let i = 0; i < 50; i++) m.set('late' + i, i); const all = [...late]; show(n, ks.length, all.length, all.slice(-1), Math.max(...m.values()), [...new Set(vs)].length);
  const cleared = m.keys(); cleared.next(); m.clear(); m.set('new', 1); show([...cleared], [...m.keys()], [...m]);
}
function* count(n) { for (let i = 0; i < n; i++) yield i; return 'end'; }
function* mixed() { yield 1; yield 'two'; yield* [3.5, null]; yield { a: 1 }; }
function* failing() { yield 1; throw new Error('stop'); }
show([...count(5)], [9, ...count(3), 8, ...count(0)], [...mixed()], [...count(3), ...mixed(), 'x'], Math.max(...count(7)));
{ const g = count(6); g.next(); g.next(); show([...g], [...g], g.next()); }
try { show([0, ...failing()]); } catch (e) { show(e.message); }
{ let t = 0; for (let i = 0; i < 200; i++) t += [...count(i % 50)].length + [...mixed()].length; show(t); }
