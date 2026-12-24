// Elements of four bytes that move over each other by less than is read at once: whole numbers, and texts, for every
// length and place. Nothing here takes both, so that both stay as small as they can be.
let bad = 0, worse = 0;
for (let n = 0; n < 40; n++) {
  const whole = [], numbers = (list) => list.join(); for (let i = 0; i < n; i++) whole.push(i); const all = numbers(whole);
  for (let at = 0; at <= n; at += at < 4 || at > n - 4 ? 1 : 5) {
    const head = whole.slice(0, at), tail = whole.slice(at), a = whole.slice(), b = whole.slice();
    a.splice(at, 0, 100); if (numbers(a) !== numbers([...head, 100, ...tail])) bad++; a.splice(at, 1); if (numbers(a) !== all) bad++;
    b.splice(at, 0, 100, 101); if (numbers(b) !== numbers([...head, 100, 101, ...tail])) bad++; b.splice(at, 2); if (numbers(b) !== all) bad++;
  }
  const d = whole.slice(), e = whole.slice(); d.copyWithin(1, 0); if (n && numbers(d) !== numbers([0, ...whole.slice(0, -1)])) bad++;
  e.unshift(7); if (numbers(e) !== numbers([7, ...whole])) bad++; e.shift(); if (numbers(e) !== all) bad++;
}
for (let n = 0; n < 40; n++) {
  const texts = []; for (let i = 0; i < n; i++) texts.push('t' + i); const all = texts.join();
  for (let at = 0; at <= n; at += at < 4 || at > n - 4 ? 1 : 5) { const c = texts.slice(); c.splice(at, 0, 'new'); if (c.join() !== [...texts.slice(0, at), 'new', ...texts.slice(at)].join()) worse++; c.splice(at, 1); if (c.join() !== all) worse++; }
}
console.log(bad, worse);
