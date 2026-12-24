// Short texts as keys, some of which the compiler can put together and some that only the runtime can.
let bad = 0, seen = 0;
const say = (what, a, b) => { seen++; if (a !== b) { bad++; if (bad < 20) console.log(what, a, b); } };
const parts = [0, 1, 9, 10, 99, 100, 999, 1000, 65535, 999999, 1000000, 2147483647, -1, -10, -2147483648];
const texts = ['', 'a', 'ab', 'abcdefg', 'abcdefgh', 'abcdefghi', 'é', '€', 'ab€', 'the quick brown fox'];
// What a key has to be equal to, found by looking at every character.
const same = (a, b) => { if (a.length !== b.length) return false; for (let i = 0; i < a.length; i++) if (a.charCodeAt(i) !== b.charCodeAt(i)) return false; return true; };
function fill(n, key) {
  const map = new Map(), set = new Set(), dict = {}, list = [];
  for (let i = 0; i < n; i++) {
    const k = key(i);
    if (!list.some(x => same(x, k))) list.push(k);
    map.set(k, (map.get(k) ?? 0) + 1);
    set.add(k);
    dict[k] = (dict[k] ?? 0) + 1;
  }
  say('sizes', `${map.size} ${set.size} ${Object.keys(dict).length}`, `${list.length} ${list.length} ${list.length}`);
  return [map, set, dict, list];
}
// One digit, then more, in a loop of its own each time.
{
  const m = new Map(), s = new Set(), d = {};
  for (let i = 0; i < 1200; i++) { m.set(String(i), i); s.add(String(i)); d[String(i)] = i; }
  let a = 0, b = 0, c = 0, e = 0;
  for (let i = 0; i < 2400; i++) { a += m.get(String(i)) ?? 1; b += s.has(String(i)) ? 1 : 0; c += d[String(i)] ?? 1; e += String(i) in d ? 1 : 0; }
  say('digits', `${a} ${b} ${c} ${e}`, '720600 1200 720600 1200');
  for (let i = 0; i < 1200; i += 3) { m.delete(String(i)); s.delete(`${i}`); delete d['' + i]; }
  a = b = c = e = 0;
  for (let i = 0; i < 1200; i++) { a += m.has(`${i}`) ? 1 : 0; b += s.has('' + i) ? 1 : 0; c += Object.hasOwn(d, String(i)) ? 1 : 0; e += d[`${i}`] === undefined ? 1 : 0; }
  say('deleted', `${a} ${b} ${c} ${e}`, '800 800 800 400');
}
// Pairs of everything.
{
  const m = new Map(), s = new Set(), d = {};
  let n = 0;
  for (const x of parts) for (const y of parts) { const v = n++; m.set(`${x},${y}`, v); s.add(`${x},${y}`); d[`${x},${y}`] = v; }
  n = 0;
  for (const x of parts) for (const y of parts) {
    const v = n++, k = [x, y].join(',');
    say('pair', m.get(`${x},${y}`), v); say('pair', m.get(k), v); say('pair', d[`${x},${y}`], v); say('pair', d[k], v);
    say('pair', s.has(`${x},${y}`), true); say('pair', s.has(k), true); say('pair', s.has(`${x};${y}`), false); say('pair', m.has(`${x},${y},`), false);
  }
}
{
  const m = new Map(), d = Object.create(null);
  let n = 0;
  for (const x of texts) for (const y of parts) { const v = n++; m.set(x + ':' + y, v); d[x + ':' + y] = v; }
  n = 0;
  for (const x of texts) for (const y of parts) {
    const v = n++;
    say('text', m.get(x + ':' + y), v); say('text', d[x + ':' + y], v); say('text', m.get(`${x}:${y}`), v);
    say('text', m.get(x + y), undefined); say('text', `${x}:${y}` in d, true); say('text', y + ':' + x in d, false);
  }
}
{
  const m = new Map();
  for (const x of texts) for (const y of texts) m.set(x + y, (m.get(x + y) ?? 0) + 1);
  for (const x of texts) for (const y of texts) { let n = 0; for (const p of texts) for (const q of texts) if (same(p + q, x + y)) n++; say('texts', m.get(x + y), n); }
}
// Different texts with the same hash, the first or the last characters of which are the same.
{
  const m = new Map(), d = {}, s = new Set();
  for (const [a, b] of [[107858, 116476], [106534, 132798], [179474, 200144]]) {
    m.set(`aaaaaaaa${a}`, a); d[`aaaaaaaa${a}`] = a; s.add(`aaaaaaaa${a}`);
    say('alike', m.get(`aaaaaaaa${b}`), undefined); say('alike', d[`aaaaaaaa${b}`], undefined); say('alike', s.has(`aaaaaaaa${b}`), false);
    m.set(`aaaaaaaa${b}`, b); say('alike', m.get(`aaaaaaaa${a}`) + m.get(`aaaaaaaa${b}`), a + b);
  }
  for (const [a, b] of [[103722, 146203], [101578, 155649], [103130, 176307]]) {
    m.set(`${a}bbbbbbbb`, a); s.add(`${a}bbbbbbbb`);
    say('alike', m.get(`${b}bbbbbbbb`), undefined); say('alike', s.has(`${b}bbbbbbbb`), false);
  }
}
// Many keys in few places, as tables grow.
for (const n of [1, 2, 5, 40, 700]) {
  const [map, set, dict, list] = fill(n, i => `k${i * 7 % 311}`);
  for (let i = 0; i < 400; i++) {
    const there = list.some(x => same(x, `k${i}`));
    say('k', map.has(`k${i}`), there); say('k', set.has(`k${i}`), there); say('k', dict[`k${i}`] !== undefined, there); say('k', map.get(`k${i}`), dict[`k${i}`]);
  }
}
{
  const [map, , dict] = fill(300, i => String.fromCharCode(97 + i % 26) + String.fromCharCode(97 + i % 7) + i % 5);
  let n = 0;
  for (const [k, v] of map) { say('letters', dict[k], v); n += v; }
  say('letters', n, 300);
}
// Pads, characters by number and parts of other texts.
{
  const m = new Map(), src = 'abcdefghijklmnopqrstuvwxyz0123456789';
  for (let i = 0; i < 500; i++) m.set(String(i).padStart(4, '0'), i);
  for (let i = 0; i < 700; i++) say('pad', m.get(String(i).padStart(4, '0')), i < 500 ? i : undefined);
  const p = new Map();
  for (let i = 0; i < 30; i++) for (let n = 0; n < 7; n++) p.set(src.slice(i, i + n), i * 10 + n);
  let sum = 0;
  for (let i = 0; i < 40; i++) for (let n = 0; n < 9; n++) { const v = p.get(src.slice(i, i + n)); if (v !== undefined) sum += v; else sum += 1000; }
  console.log('slices', sum);
  const c = new Map();
  for (let i = 0; i < 700; i++) c.set(String.fromCharCode(i), i);
  for (let i = 0; i < 800; i++) say('codes', c.get(String.fromCharCode(i)), i < 700 ? i : undefined);
}
// The string itself is needed as well.
{
  const m = new Map(), all = [];
  let long = 0;
  for (let i = 0; i < 300; i++) { const k = `${i % 13}/${i % 7}`; if (m.has(k)) m.get(k).push(i); else { m.set(k, [i]); all.push(k); } long += k.length; }
  console.log('needed', all.length, long, all[5], all[90], m.get(all[12]).join());
}
console.log(seen, bad);
