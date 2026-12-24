// What the collector has to find on its own: captured variables, storage behind arrays and views, and properties of
// functions. Only collections of everything, with junk in what is free, show that it does.
const junk = (n) => { let s = 0; for (let i = 0; i < n; i++) s += [i, i + 1].length; return s; };

// Closures that capture every kind of value, some with properties of their own.
function mk(i) {
  const o = { i }, s = 'text' + i, n = i * 1.5, k = i | 0, a = [i, i + 1], u = i % 2 ? undefined : i, m = i % 3 ? 'm' + i : null, b = i % 2 === 0;
  const f = () => [o.i, s, n, k, a, u, m, b];
  if (i % 3 === 0) f.tag = 't' + i;
  if (i % 4 === 0) { f.list = [i]; f.num = i; }
  return f;
}
const kept = [];
for (let i = 0; i < 300; i++) kept.push(mk(i));
junk(5000);
let bad = 0;
kept.forEach((f, i) => {
  const [oi, s, n, k, a, u, m, b] = f();
  if (oi !== i || s !== 'text' + i || n !== i * 1.5 || k !== i || a.length !== 2 || a[1] !== i + 1 || u !== (i % 2 ? undefined : i) || m !== (i % 3 ? 'm' + i : null) || b !== (i % 2 === 0)) bad++;
  if (f.tag !== (i % 3 === 0 ? 't' + i : undefined) || (i % 4 === 0 ? f.list[0] !== i || f.num !== i : f.list !== undefined)) bad++;
});
console.log(bad, kept[12].tag, kept[12].list, kept[12].num, kept[7]());
const counter = () => { let c = 0, d = {}; return { up: () => ++c, name: (x) => { d = { x, c }; return d; }, get: () => d }; };
const counters = [];
for (let i = 0; i < 200; i++) counters.push(counter());
junk(3000);
for (let r = 0; r < 3; r++) { counters.forEach((c, i) => { c.up(); if (i % 2) c.name('n' + i); }); junk(1000); }
console.log(counters[3].get(), counters[4].get(), counters[199].up());
// So many properties that they move to a table.
function many(o) { const f = () => o.x; for (let i = 0; i < 150; i++) f['p' + i] = i; return f; }
const tables = [1, 2, 3].map((x) => many({ x }));
junk(3000);
console.log(tables.map((f) => f() * 1000 + f.p7), Object.keys(tables[1]).length, delete tables[0].p3, tables[0].p3, tables[0]());

// Views of storage that nothing else refers to.
const views = [];
for (let i = 0; i < 40; i++) { const a = new Float64Array(20 + i); for (let j = 0; j < a.length; j++) a[j] = i + j / 8; views.push(i % 2 ? a.subarray(7) : a); }
junk(6000);
let sum = 0;
for (const v of views) for (const x of v) sum += x;
console.log(sum, views[3][0], views[4][0]);

// The code keeps the address of `a` only for its length and its elements, which are looked up each time.
let last = null;
function apart(n) {
  const a = [n + 0.5, n + 1.5, n + 2.5, n + 3.5, n + 4.5, n + 5.5, n + 6.5, n + 7.5, n + 8.5, n + 9.5, n + 10.5, n + 11.5, n + 12.5, n + 13.5, n + 14.5, n + 15.5, n + 16.5, n + 17.5, n + 18.5, n + 19.5, n + 20.5, n + 21.5, n + 22.5, n + 23.5, n + 24.5, n + 25.5, n + 26.5, n + 27.5, n + 28.5, n + 29.5];
  const b = [n + 0.5];
  const c = n > 100 ? a : b;
  let s = 0;
  for (let i = 0; i < 3000; i++) { last = { x: i, y: [i, n] }; c.push(i + 0.5); s += a.length + a[i % 5]; }
  return s + ':' + b.length;
}
console.log(apart(1), apart(2), apart(101), last);
// Closures that are the only way to what they captured, of each kind and in every place.
{
  const make = (i) => { const o = { v: 'text' + i }, s = 'own' + i, n = i + 0.5, l = [i, [i]]; let u = i % 2 ? 'odd' + i : i; return (k) => { if (k) u = [u, k]; return [o.v, s, n, l[1][0], u]; }; };
  const fs = [], hold = { f: null };
  for (let i = 0; i < 400; i++) { fs.push(make(i)); if (i % 9 === 0) hold.f = make(-i); if (i % 5 === 0) fs[i >> 1]('k' + i); }
  let trash = []; for (let i = 0; i < 20000; i++) { trash.push({ i, t: [i] }); if (trash.length > 500) trash = []; }
  let bad = 0; for (let i = 0; i < 400; i++) { const [a, b, c, d, u] = fs[i](''); if (a !== 'text' + i || b !== 'own' + i || c !== i + 0.5 || d !== i || (typeof u === 'object' ? u.length !== 2 : u !== (i % 2 ? 'odd' + i : i))) bad++; }
  console.log(bad, hold.f(''), fs[399](''), fs[7]('x'), fs[0](''));
}
