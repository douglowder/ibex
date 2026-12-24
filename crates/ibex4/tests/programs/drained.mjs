// Sets and maps that lose entries while others go over them.
const rnd = ((s) => () => { s = Math.imul(s, 1103515245) + 12345 | 0; return (s >>> 8) / 16777216; })(5);
const out = [];
for (let round = 0; round < 40; round++) {
  const n = rnd() * 60 | 0, s = new Set(), m = new Map(); let log = '';
  for (let i = 0; i < n; i++) { s.add(i); m.set('k' + i, { i }); }
  const slow = s.values(), pairs = m[Symbol.iterator]();
  for (let i = 0; i < 90; i++) {
    const way = rnd() * 9 | 0, k = rnd() * (n + 20) | 0;
    if (way < 4) { s.delete(k); m.delete('k' + k); }
    else if (way === 4) { const [x] = s; if (x !== undefined) { s.delete(x); log += x + ','; } const f = m.keys().next(); if (!f.done) { m.delete(f.value); log += f.value; } }
    else if (way === 5) { s.add(k); m.set('k' + k, { i: -k }); }
    else if (way === 6) { const x = slow.next(); log += x.done ? '.' : x.value + ';'; const p = pairs.next(); log += p.done ? '!' : p.value[0] + p.value[1].i; }
    else if (way === 7) { let c = 0; for (const x of s) { if (x % 3 === 0) s.delete(x); else c += x; } for (const [q, v] of m) if (v.i % 4 === 1) m.delete(q); else c += v.i; log += c + '/'; }
    else if (k % 23 === 0) { s.clear(); m.clear(); log += 'C'; }
    else { const t = new Set(s), u = new Map(m); t.add(-1); u.delete('k' + (k + 1)); log += [...t].length + '=' + [...u.keys()].length + ' '; s.forEach((x) => { if (x === k) s.delete(k + 1); }); }
  }
  out.push(log + '|' + [...s].join() + '|' + [...m].map(([a, b]) => a + b.i).join() + '|' + s.size + m.size);
}
console.log(out.join('\n'));
const q = new Set(Array.from({ length: 3000 }, (_, i) => i)); let t = 0; while (q.size) { const [x] = q; q.delete(x); t += x; if (x % 5 === 0 && x < 9000) q.add(x + 3000); } console.log(t);
const w = new Map(Array.from({ length: 3000 }, (_, i) => [i, 'v' + i])); for (let i = 0; i < 2990; i++) w.delete(i); let c = 0; for (let i = 0; i < 100; i++) for (const [k, v] of w) c += k + v.length; console.log(c, new Map(w).size, JSON.stringify([...new Map(w)]));
const o = {}; for (let i = 0; i < 300; i++) o['p' + i] = i; for (let i = 0; i < 290; i++) delete o['p' + i]; console.log(Object.keys(o).join(), JSON.stringify({ ...o })); for (const k in o) { delete o[k]; break; } console.log(Object.keys(o)[0]);
