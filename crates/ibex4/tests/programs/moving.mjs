// Elements that move over each other, for every length and place, in arrays of every kind.
const kinds = { whole: (i) => i, fraction: (i) => i + 0.5, text: (i) => 't' + i, mixed: (i) => (i % 2 ? i : 's' + i) };
for (const [name, make] of Object.entries(kinds)) {
  let bad = 0, sum = 0;
  for (let n = 0; n < 40; n++) for (let at = 0; at <= n; at += at < 4 || at > n - 4 ? 1 : 5) for (const [gone, come] of [[1, 0], [0, 1], [2, 1], [3, 0], [0, 2]]) {
    const a = Array.from({ length: n }, (_, i) => make(i)), want = []; for (let i = 0; i < at; i++) want[i] = a[i];
    for (let i = 0; i < come; i++) want.push(make(100 + i)); for (let i = at + gone; i < n; i++) want.push(a[i]);
    const out = come === 0 ? a.splice(at, gone) : come === 1 ? a.splice(at, gone, make(100)) : a.splice(at, gone, make(100), make(101));
    if (a.length !== want.length || a.some((x, i) => x !== want[i]) || out.length !== Math.min(gone, n - at)) bad++;
    sum += a.length;
  }
  for (let n = 1; n < 40; n++) { const a = Array.from({ length: n }, (_, i) => make(i)), b = [...a]; a.copyWithin(1, 0); if (a.some((x, i) => x !== b[Math.max(i - 1, 0)])) bad++; const c = [...b]; c.copyWithin(0, 1); if (c.some((x, i) => x !== b[Math.min(i + 1, n - 1)])) bad++; const d = [...b]; d.shift(); d.unshift(b[0], b[0]); if (d.some((x, i) => x !== b[Math.max(i - 1, 0)])) bad++; }
  console.log(name, bad, sum);
}
