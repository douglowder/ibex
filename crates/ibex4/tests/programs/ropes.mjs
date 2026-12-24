// Strings that were only joined, not written out, reach functions that need to see their characters. Those run while
// compiled code has new objects of its own that the runtime hasn't been told about.
const parts = ['alpha-beta-gamma-delta', 'one two three four five', 'the quick brown fox jumps', 'x'.repeat(40)];
const long = (i) => parts[i % 4] + '/' + i + '/' + parts[(i + 1) % 4];
function fresh(i) { return { a: i, b: i + 1, c: [i, i * 2, i * 3] }; }
function whole(o, i) { return o.a === i && o.b === i + 1 && o.c.length === 3 && o.c[2] === i * 3; }

const m = new Map(), s = new Set();
for (let i = 0; i < 50; i++) { m.set(long(i), i); s.add(long(i * 2)); }
let bad = 0, hits = 0, sum = 0;
for (let i = 0; i < 4000; i++) {
  const p = fresh(i), q = fresh(i + 1);
  const v = m.get(long(i % 60));
  const r = fresh(i + 2);
  if (s.has(long(i % 100))) hits++;
  const t = fresh(i + 3);
  if (v !== undefined) sum += v;
  if (!whole(p, i) || !whole(q, i + 1) || !whole(r, i + 2) || !whole(t, i + 3)) bad++;
}
console.log(bad, hits, sum);

// The same for comparisons, of values that could be anything and of strings.
const mixed = [1, 'x', null, undefined, true, 2.5];
function pick(i) { return i % 7 === 6 ? long(i) : mixed[i % 7]; }
bad = hits = 0;
for (let i = 0; i < 4000; i++) {
  const p = fresh(i), a = pick(i), b = pick(i % 3 === 0 ? i : i + 1), q = fresh(i + 1);
  if (a === b) hits++;
  const r = fresh(i + 2);
  if (long(i) === long(i % 3 === 0 ? i : i + 4)) hits += 10;
  const t = fresh(i + 3);
  if (long(i) < long(i + 1)) hits += 100;
  const u = fresh(i + 4);
  switch (a) { case 'alpha': hits += 1e4; break; case long(6): hits += 1e5; break; case 2.5: hits += 1e6; }
  if (!whole(p, i) || !whole(q, i + 1) || !whole(r, i + 2) || !whole(t, i + 3) || !whole(u, i + 4)) bad++;
}
console.log(bad, hits);

// Names, conversions, and a string that is true or false.
bad = hits = 0;
const box = {};
for (let i = 0; i < 40; i++) box[long(i)] = i;
for (let i = 0; i < 2000; i++) {
  const p = fresh(i), k = long(i % 50), q = fresh(i + 1);
  if (k in box) hits++;
  const r = fresh(i + 2);
  if (box[k] !== undefined) hits += 100;
  const t = fresh(i + 3);
  if ((i % 2 ? long(i) : pick(i)) && typeof pick(i) !== 'symbol') hits += 1e4;
  if (Number('0'.repeat(20) + (i % 9)) === i % 9) hits += 1e6;
  if (!whole(p, i) || !whole(q, i + 1) || !whole(r, i + 2) || !whole(t, i + 3)) bad++;
}
console.log(bad, hits);

// Two that go on from the same text.
{
  let bad = 0;
  for (let i = 0; i < 300; i++) {
    let a = 'x'.repeat(i * 7 % 900); a += 'abc' + i; a += 'def' + i; a += 'ghi' + i;
    const b = a + '11111' + i, c = a + '22222' + i, d = b + '3', e = b + '4', want = 'x'.repeat(i * 7 % 900) + 'abc' + i + 'def' + i + 'ghi' + i;
    if (b !== want + '11111' + i || c !== want + '22222' + i || d !== want + '11111' + i + '3' || e !== want + '11111' + i + '4' || a !== want) bad++;
  }
  console.log('shared', bad);
}
