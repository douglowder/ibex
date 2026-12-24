// Arrays that grow and shrink at both ends, with every kind of element, beside others that take what is free.
const rnd = ((s) => () => { s = Math.imul(s, 1103515245) + 12345 | 0; return (s >>> 8) / 16777216; })(11);
const kinds = [(i) => i, (i) => i + 0.5, (i) => 'text ' + i, (i) => ({ i }), (i) => (i % 3 ? i : 'x' + i), (i) => [i, i + 1]];
const show = (x) => typeof x === 'object' ? JSON.stringify(x) : String(x);
let sum = 0; const keep = [];
for (const [k, make] of kinds.entries()) {
  const a = [], b = []; let n = 0;
  for (let round = 0; round < 60; round++) {
    const way = rnd() * 7 | 0, many = rnd() * 90 | 0;
    for (let j = 0; j < many; j++) {
      const x = make(n++);
      if (way < 2) { a.unshift(x); b.splice(0, 0, x); }
      else if (way === 2) { a.push(x); b.push(x); }
      else if (way === 3) { if (a.shift() !== b.shift()) console.log('shift', k, n); }
      else if (way === 4) { a.unshift(x, make(n), make(n + 1)); b.splice(0, 0, x, a[1], a[2]); }
      else if (way === 5) { a.pop(); b.pop(); }
      else { a.splice(0, 1, x, make(n)); b.splice(0, 1); b.unshift(x, a[1]); }
      if (j % 11 === 0) keep[(n * 7 + k) % 40] = [make(n), 'k' + n, { n }];
      sum += a.length;
    }
    if (a.length !== b.length || a.some((x, i) => x !== b[i])) console.log('different', k, round, a.length, b.length);
  }
  console.log(k, a.length, show(a[0]), show(a.at(-1)), show(a[a.length >> 1]), a.slice(0, 5).map(show).join('|'));
}
// Long ones, whose storage has pages of its own.
const q = Array.from({ length: 5000 }, (_, i) => ({ i })); let s = 0;
for (let i = 0; i < 9000; i++) { q.unshift({ i: -i }); s += q.pop().i; if (i % 3 === 0) { q.push({ i }); s += q.shift().i; } if (i % 100 === 0) keep.push('t' + i); }
console.log(sum, s, q.length, q[0].i, q[4999].i, keep.length, keep.at(-1));
