// Objects made from lists of pairs, and what's put aside to make the next ones quickly.
const show = (...a) => console.log(...a);
const attempt = (f) => { try { return f(); } catch (e) { return `${e.name}: ${e.message}`; } };
const make = (names, f) => Object.fromEntries(names.map((n, i) => [n, f(i)]));

// The same names again and again, with values of other kinds.
const names = ['id', 'title', 'price', 'open'];
const values = [(i) => i, (i) => i + 0.5, (i) => 'v' + i, (i) => (i ? null : undefined), (i) => [i], (i) => i % 2 === 0];
for (const f of values) for (let k = 0; k < 3; k++) { const o = make(names, f); o.id = 'changed'; o.extra = k; show(o, o.title, o.price); }
class Item { constructor(i) { this.id = i; this.title = 't' + i; this.price = i / 2; } }
show(new Item(3), make(['price', 'title', 'id'], (i) => i), make(['price', 'title', 'id'], (i) => 'x' + i), make(['price', 'title', 'id'], (i) => -0));

// Names that come twice, names that are numbers, none at all, and many.
for (let k = 0; k < 4; k++) show(Object.fromEntries([['a', 1], ['b', 2], ['a', k]]), Object.fromEntries([['2', 'x'], ['b', k], ['1', 'y']]), Object.fromEntries([]));
for (let k = 0; k < 4; k++) { const o = make(Array.from({ length: 90 }, (_, i) => 'n' + (i * 7) % 90), (i) => i + k); show(Object.keys(o).length, o.n7, o.n83, delete o.n7, o.n7, Object.keys(o).slice(0, 4)); }
for (let k = 0; k < 40; k++) { const o = make(['p' + k % 20, 'q' + k % 7], (i) => k * i); if (k % 9 === 0) show(o); }

// Where the pairs come from.
const m = new Map([['x', 1], [2, 'two'], [null, 3], [1.5, 4]]);
show(Object.fromEntries(m), Object.fromEntries(m.entries()), Object.fromEntries(new Set([['s', 1]])), Object.fromEntries(Object.entries({ z: 1, y: [2] })));
function* some() { yield ['g', 1]; yield { 0: 'h', 1: 2 }; yield ['i']; yield []; }
show(Object.fromEntries(some()));
show(attempt(() => Object.fromEntries([['a', 1], 5])), attempt(() => Object.fromEntries([null])), attempt(() => Object.fromEntries([['a', 1], , ['b', 2]])));
const text = { toString() { return 'made'; } };
show(Object.fromEntries([[text, 1], [[1, 2], 2], [true, 3]]));
show(attempt(() => Object.fromEntries([['a', 1], [{ toString() { throw new Error('no'); } }, 2]])), Object.fromEntries([['a', 1], ['b', 2]]));

// Split at one character.
for (const s of ['', ',', 'a', 'ab', 'a,', ',a', 'a,b', 'ab,cd,,ef,', 'x'.repeat(50) + ',' + 'y'.repeat(70) + ',z', 'żółw,ab', 'é,è,ab']) show(s.split(','), s.split(',', 2), s.split(',', 0), s.split(',').map((x) => x.length));
const parts = 'one two  three '.split(' ');
parts.push('more'); parts[0] += '!';
show(parts, 'a b'.split(' ', -1), 'a\u0142b\u0142c'.split('\u0142'));

// Replace by text.
const q = '"quoted"';
show(q.replace(/^"|"$/g, ''), 'plain'.replace(/^"|"$/g, ''), q.replace(/"/, ''), q.replace(/"/g, '$&$&'), 'aXbXc'.replace(/x/gi, '$$'), 'abc'.replace(/(b)(c)?/, '[$2$1$3]'), 'abc'.replace(/x*/g, '-'));
show('aaa'.replace(/a/y, 'b'), 'baa'.replace(/a/gy, 'b'), 'aab'.replace(/a/gy, 'c'), 'żółw'.replace(/ó/g, 'o'), 'aób'.replace(/ó/, 'o').length, 'ab'.replace(/b/, '\u0142'), '😀a😀'.replace(/(?:)/gu, '.'));
const g = /a/g; g.lastIndex = 2;
show('aaaa'.replace(g, 'b'), g.lastIndex); g.lastIndex = 3; show('xyz'.replace(g, 'b'), g.lastIndex);

// Characters of a set in text of every length around the sizes that are looked at together.
const sum = (list) => list.map((x) => x.length).join('.') + '=' + list.join('|').length;
for (const n of [0, 1, 2, 15, 16, 17, 31, 32, 33, 62, 63, 64, 65, 66, 127, 128, 129, 200, 256]) {
  let t = '', u = '', v = '';
  for (let i = 0; i < n; i++) { t += (i * i) % 7 < 2 ? ' ' : 'abcdefg'[i % 7]; u += i % 64 > 60 || i % 3 === 0 ? ',' : 'x'; v += i % 90 < 70 ? '-' : 'y'; }
  for (const s of [t, u, v]) {
    show(n, sum(s.split(/\s+/)), sum(s.split(/\W+/)), sum(s.split(',')), sum(s.split(/[,-]/, 5)), sum(s.match(/\w+/g) ?? ['none']), sum(s.match(/[a-c]/g) ?? []), s.replace(/[\s,-]+/g, '_').length, s.replace(/\W/g, '').length, s.replace(/[^x]/g, '<$>').length);
  }
}
show('a1b22c333'.split(/\d+/), 'a1b22c333'.split(/\d{2,}/), 'a1b22c333'.split(/\d{1,2}/), 'a1b22c333'.match(/\d{1,2}/g), 'a1b22c333'.replace(/\d{2}/g, '#'), 'caf\xe9 \xfcber'.split(/[^\w]+/), 'caf\xe9 \xfcber'.match(/[\xe0-\xff]/g));
show('żółw i  kot'.split(/\s+/), 'żółw i  kot'.replace(/\s+/g, '_'), 'żółw i  kot'.match(/\S+/g), 'a\0b\0\0c'.split(/\0+/), 'a\0b\0\0c'.split('\0').length, 'AbC'.split(/[b]+/i), 'x y'.split(/ /y));

// Sums of what may be numbers or text.
const mixed = [1, 'a', 2.5, '3', -0, 'b' + 1, 2147483647, null, undefined, true, [4], { valueOf: () => 7 }];
let line = '';
for (const p of mixed) { for (const r of mixed) { const z = p + r; line += Object.is(z, -0) ? '-0 ' : typeof z === 'number' ? `${z} ` : `"${z}" `; } line += '/ '; }
show(line);
const counts = {};
for (const w of 'to be or not to be toString is constructor'.split(' ')) if (w !== 'constructor') counts[w] = (counts[w] || 0) + 1;
show(Object.keys(counts).length, counts.to, counts.be, counts.is, String(counts.toString).slice(0, 8), typeof counts.toString);
show(String(Math.max), String([].map), '' + parseInt, `${JSON.stringify}`, [Array.isArray].join(), Math.max + 1, Number(Math.max));
