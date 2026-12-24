// Parts of strings: every kind of position on every kind of text, on their own, as keys, compared, and as parts of
// other texts, short ones and growing ones.
let n = 0, h = 7;
const add = x => { const t = typeof x === 'string' ? x : String(x); n++; h = Math.imul(h, 31) + t.length | 0; for (let i = 0; i < t.length; i++) h = Math.imul(h, 31) + t.charCodeAt(i) | 0; };
const grown = (a, k) => { let t = a; for (let i = 0; i < k; i++) t += 'xy' + i; return t; };
const long = Array.from({ length: 60 }, (_, i) => 'part' + i).join(' ');
const texts = ['', 'a', 'é', '€', 'ab', 'a€', 'abc', 'abcdefg', 'abcdefgh', 'abcdefghi', 'the quick brown fox', 'the qu€ck brown fox', 'abcdefghijklmno', 'abcdefghijklmnop', 'éàüöäßçñ and more', long, long.slice(40), long + '€' + long, grown('start', 30), grown('€', 20), 'a,b,,c;dd;', '   ', '\0\0a\0'];
const places = [0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 40, 1000, -1, -2, -3, -8, -9, -16, -1000, NaN, 2.7, -0.5];
const map = new Map(), seen = new Set(), counts = {};
let growing = '', wide = '€';
for (const s of texts) for (const i of places) {
  add(s.slice(i)); add(s.substring(i)); add(s.substr(i)); add(s.at(i) ?? '-'); add(s.charAt(i)); add(s.slice(i, i + 1)); add(s.slice(i, i + 2)); add(s.slice(i, i + 9)); add(s.substr(i, 3)); add(s.slice(0, i)); add(s.slice(1, i)); add(s.slice(i, -1)); add(s.slice(i, -9));
  add(s.slice(-2)); add(s.slice(2, -2)); add(s.slice(-3, -1)); add(s.slice(0, 1)); add(s.slice(1, 2)); add(s.slice(1, 16)); add(s.slice(1, 17));
  for (const j of places) {
    const x = s.slice(i, j), y = s.substring(i, j);
    add(x); add(y);
    map.set(s.slice(i, j), (map.get(s.slice(i, j)) ?? 0) + 1); seen.add(s.substring(i, j)); counts[s.slice(i, j)] = (counts[s.slice(i, j)] ?? 0) + 1;
    if (!map.has(x) || !seen.has(y) || !(x in counts) || s.slice(i, j) !== x || !seen.has(s.substring(i, j) + '')) console.log('lost', s, i, j);
    add(`<${s.slice(i, j)}>`); add(s.slice(i, j) + s.slice(j, i)); add(s.slice(i, j) + ',' + n); add('k' + s.slice(i, j) + s.slice(i, i + 1));
    if (s.slice(i, i + 3) === 'abc' || s.slice(i, j) === 'a' || s.slice(i, j) === '') n += 3;
    if (growing.length < 60000) { growing += s.slice(i, j); growing += '.'; growing += s.slice(i, i + 1) + i; }
    if (wide.length < 60000) wide += s.substring(i, j) + '€' + s.slice(-1);
  }
}
add(growing); add(wide);
console.log(n, h, map.size, seen.size, Object.keys(counts).length, growing.length, wide.length);
add([...map.keys()].join('|')); add([...map.values()].join()); add([...seen].join('|')); add(Object.entries(counts).join());
console.log(n, h);
// Parts of short texts that never become strings of their own.
const pad = x => ('0' + x).slice(-2), cut = (a, b) => (a + ':' + b).slice(1, 4), first = (a, b) => (a + '-' + b).slice(0, 2), one = (a, i) => ('v' + a).charAt(i);
const all = new Map();
for (let i = 0; i < 1200; i++) {
  add(pad(i % 100)); add(cut(i, i * 3)); add(first(i % 9, i)); add(one(i, i % 6)); add(('00' + i).slice(-3)); add(('' + i).slice(1)); add(('n' + i).slice(1, 3)); add((i + 'px').slice(0, -2)); add(`${i % 24}:${pad(i % 60)}`);
  add(('ab' + i).charCodeAt(i % 7)); add(('ab' + i).at(-1)); add(('ab' + i)[3] ?? '-'); add((i + ',' + i).indexOf(',')); add(('x' + i).slice(-1) === '7'); add(('key' + i).startsWith('key1')); add(('key' + i).slice(3, 4).charCodeAt(0));
  for (const k of [pad(i % 100), cut(i, i), `${i % 24}:${pad(i % 60)}`, ('00' + i).slice(-3), one(i, 1)]) all.set(k, (all.get(k) ?? 0) + 1);
  if (!all.has(pad(i % 100)) || !all.has(('00' + i).slice(-3))) console.log('lost', i);
}
console.log(n, h, all.size, [...all.keys()].join(' ').length);
add([...all].join(';'));
console.log(n, h);
// From a position that's surely a whole number to the next one, also below zero.
for (const s of ['', 'a', 'abc', 'abcdefghij', 'long enough to be a string of its own', 'wide €uro λόγος text', 'x'.repeat(130) + 'yz']) {
  let line = '';
  for (let i = -5; i < 5; i++) line += `${s.slice(i, i + 1)},${s.slice(i, 1 + i)},${s.substring(i, i + 1)},${s.slice(i, i + 2)},${s.charAt(i)};`;
  for (let i = 0; i < 5; i++) line += `${s.slice(i, i + 1)},${s.slice(i, i + 0)},${s.slice(-i, 1 - i)},${s.slice(i - 3, i - 2)};`;
  console.log(line);
}
