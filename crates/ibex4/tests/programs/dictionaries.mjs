// Objects that are filled under names computed at run time, which are tables from the start, and strings gone over
// character by character.
const show = (...x) => console.log(...x);
const attempt = (f) => { try { return f(); } catch (e) { return `${e.name}: ${e.message}`; } };
const join = (a, b) => a + b;

// Names that are numbers, or look like numbers, or nearly.
const d = {};
for (const k of ['b', 'a', '10', '2', '02', '-1', '1.5', '', '0', '4294967294', '4294967295', '2147483647', '2147483648', '1e3', ' 1', 'NaN', 'gr\u00fcn', '\u4e16', '\u0661']) d[k] = `<${k}>`;
show(d, Object.keys(d).length);
const numbers = [0, -0, 1, 2, 10, -1, 1.5, 1e3, 1e21, NaN, Infinity, 2147483647, 2147483648, 4294967294, 4294967295, 0.1 + 0.2];
show(numbers.map((n) => d[n]));
for (const n of numbers) d[n] = (d[n] ?? '') + n;
show(d);
show(d[join('1', '0')], d[join('gr\u00fc', 'n')], d['10'], d[10], '10' in d, 10 in d, 11 in d, -0 in d, 'c' in d);

// Every other kind of key.
const odd = {}, keys = [undefined, null, true, false, [1, 2], [], {}, { toString: () => 'made up' }, 'plain'];
keys.forEach((k, i) => { odd[k] = i; });
show(odd, keys.map((k) => odd[k]), keys.map((k) => k in odd));

// What every object inherits is still there, and gives way to the program's own.
const bare = {};
const names = ['toString', 'hasOwnProperty', 'nothing', 'valueOf2'];
bare['x' + names.length] = 1;
show(names.map((n) => typeof bare[n]), names.map((n) => n in bare), bare.toString(), String(bare), bare.hasOwnProperty('x4'), bare.hasOwnProperty('toString'));
for (const n of names) bare[n] = n.length;
show(bare, names.map((n) => bare[n]), names.map((n) => Object.hasOwn(bare, n)));

// Known and unknown names together, reads of what isn't there, and values of all kinds.
function mixed(words) {
  const o = {};
  let n = 0;
  o.count = 0;
  for (const w of words) { if (!o[w]) { o[w] = { w, n: 0 }; n++; } const e = o[w]; e.n++; o.count++; o.last = w; }
  return [o, n, o.count, o.last, o.missing, o['mis' + 'sing2'], o.count2 ?? 'none'];
}
show(mixed('a b c a b a count2'.split(' ')));
const values = {};
[1, 1.5, -0, NaN, 'text', '', null, undefined, true, [1], { a: 1 }, () => 1, 2 ** 40, 1e300].forEach((v, i) => { values['v' + i] = v; });
show(values, Object.keys(values).map((k) => typeof values[k]).join(), Object.is(values.v2, -0));
let nested = {};
for (const path of ['a.b.c', 'a.b.d', 'a.x', 'y']) { let at = nested; for (const p of path.split('.')) at = at[p] ??= {}; at.end = path; }
show(JSON.stringify(nested), nested.a.b.c.end, nested.a.b.zz?.end, attempt(() => nested.a.q.end), attempt(() => { nested.a.q.end = 1; }));

// Deleting, putting back, and going over an object that changes.
const gone = {};
for (let i = 0; i < 20; i++) gone[i % 2 ? 'k' + i : i] = i;
for (let i = 0; i < 20; i += 3) show.length, delete gone[i % 2 ? 'k' + i : i];
show(gone, delete gone.nothing, delete gone.k1, delete gone['k1'], gone.k1, gone[2], gone['2']);
gone.k1 = 'back'; gone[0] = 'first again';
const seen = [];
for (const k in gone) { seen.push(k); delete gone['k' + (+k.slice(1) + 4)]; if (k === '2') { delete gone[4]; gone.fresh = 1; } }
show(seen.join(), Object.entries(gone).join(' '));

// Attributes, and freezing.
const plain = {}, k9 = 'k' + 9;
plain[k9] = 1; plain.b = 2; plain[3] = 3;
Object.defineProperty(plain, 'secret', { value: 7, enumerable: false });
plain[k9]++;
show(plain, plain.secret, plain[join('sec', 'ret')], Object.keys(plain), attempt(() => { plain[join('sec', 'ret')] = 8; }), plain[k9], plain[3], '3' in plain);
const ice = {};
for (const c of 'xyz') ice[c] = c.charCodeAt(0);
ice[1] = 'one';
Object.freeze(ice);
show(ice, ice[join('', 'x')], ice[1], attempt(() => { ice[join('', 'x')] = 1; }), attempt(() => { ice.w = 1; }), attempt(() => { ice[2] = 1; }), attempt(() => delete ice.x), ice);
const big = {};
for (let i = 0; i < 100; i++) big['p' + i] = i;
Object.freeze(big);
show(attempt(() => { big.p5 = 1; }), attempt(() => { big.q = 1; }), attempt(() => delete big.p7), big.p5, Object.keys(big).length);
const melt = {};
melt['a' + 1] = 1;
const trick = { toString() { Object.freeze(melt); return 'a1'; } };
show(attempt(() => { melt[trick] = 2; }), melt);

// Copies, and everything that lists.
const from = {};
for (const w of ['q', '7', 'p', '3']) from[w] = w + w;
const copy = { ...from, own: 1 }, { q, ...rest } = from, added = Object.assign({}, from, { p: 0 });
from.q = 'changed';
show(copy, q, rest, added, structuredClone(from), JSON.stringify(from), JSON.stringify(from, null, 1), Object.values(from), Object.entries(from), Object.fromEntries(Object.entries(from)));
show(Object.entries(from).map(([k, v]) => typeof k + v).join(), JSON.parse(JSON.stringify(copy)));
const one = (k, v) => ({ [k]: v }), many = ['a', 'b', 'a'].reduce((all, k, i) => ({ ...all, [k]: i }), {});
show(one('key', 1), one(5, 'five'), one('__proto__', 2), many, { ...one('z', 1), y: 2 });

// Grown past every size at which the table changes, with numbers, text and both.
function fill(n, name) { const o = {}; for (let i = 0; i < n; i++) o[name(i)] = i; let t = 0; for (let i = 0; i < n; i++) t += o[name(i)]; let c = 0; for (const k in o) c += o[k] === undefined ? 1000 : 1; return [t, c]; }
for (const n of [0, 1, 2, 3, 8, 9, 16, 17, 100, 1000]) show(n, fill(n, (i) => i), fill(n, (i) => 'n' + i), fill(n, (i) => i % 2 ? i : 'n' + i), fill(n, (i) => i * 1.5), fill(n, (i) => -i));

// The same code for a dictionary, a record, an array and a string.
const pick = (o, k) => o[k];
show(pick(from, 'q'), pick({ q: 1 }, 'q'), pick([4, 5], '1'), pick([4, 5], 1), pick('text', 2), pick(from, 7), pick(from, 'zzz'), attempt(() => pick(null, 'q')), attempt(() => pick(undefined, 7)));
const put = (o, k, v) => { o[k] = v; return o; };
show(put({}, 'a', 1), put({}, 1, 1), put([1], 1, 2), put({ z: 0 }, 'z', 5), attempt(() => put(null, 'a', 1)));
show('q' in from, 7 in [1, 2, 3], 1 in [1, 2, 3], 1 in [1, , 3], '1' in [1, 2], -1 in [1], 0.5 in [1], attempt(() => 'a' in 'abc'));

// Strings, character by character.
const letters = (s) => { const out = []; for (const c of s) out.push(c); return out.join('|') + '#' + out.length; };
show(letters(''), letters('a'), letters('plain'), letters('gr\u00fcn'), letters('\u4e16\u754c'), letters('a\ud83d\ude00b'), letters('\ud83d'), letters('\ude00\ud83d'), letters(join('ro', 'pe'.repeat(20))));
const [h1, h2, h3] = 'hi', [e1, e2] = '\ud83d\ude00!', [, ...tail] = 'tail\ud83d\ude00', [def = 'default'] = '';
show(h1, h2, h3, e1, e2, tail, def);
function* spell(s) { for (const c of s) yield c + c; }
async function slowly(s) { let t = ''; for (const c of s) t = await (c + t); return t; }
show([...spell('ab\u4e16')], await slowly('abc\ud83d\ude00'), [...'a\ud83d\ude00'], Array.from('xyz', (c, i) => c + i));
const counts = {};
for (const c of 'mississippi') { if (c === 'm') continue; counts[c] = (counts[c] || 0) + 1; if (c === 'q') break; }
show(counts, Object.entries(counts).sort(([a, x], [b, y]) => y - x || (a < b ? -1 : 1)).map(([c, n]) => c + n).join(''));
let loops = 0;
outer: for (const a of 'abc') for (const b of 'xyz') { loops++; if (b === 'y') continue outer; try { if (a === 'c') throw new Error(b); } catch (e) { loops += 10; } }
show(loops);

// Properties defined under names computed at run time.
function defined(names, d) {
  const o = {};
  for (const n of names) { o[n + n] = n; Object.defineProperty(o, n, { value: n.length, ...d }); }
  const got = [];
  for (const n of names) { got.push(attempt(() => { o[n] += 1; return o[n]; }), attempt(() => delete o[n])); o[n + n] += '!'; }
  return [o, got.join(', '), Object.keys(o), JSON.stringify(o)];
}
show(defined(['a', 'bb', '7'], {}));
show(defined(['a', 'bb', '7'], { writable: true, enumerable: true }));
show(defined(['c'], { configurable: true }));
const record = { x: 1, y: 2 };
for (const k of Object.keys(record)) Object.defineProperty(record, k, { value: record[k] * 2, writable: k === 'x' });
record.x = 5;
show(record, attempt(() => { record.y = 5; }), record.y, attempt(() => Object.defineProperty(null, 'a', { value: 1 })));
