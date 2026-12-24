// `new Array(n).fill(x)` is made in one go, and never lacks an element.
const a = new Array(5).fill(0), b = Array(3).fill('x'), c = new Array(4).fill(), d = new Array(0).fill(1.5), e = new Array(2).fill(null);
console.log(a, b, c, d, e, a.length, 0 in a, 5 in a, a[5], a[-1]);
a[2] = 7; a[5] = 8; a.push(9);
console.log(a, a.length);
a[9] = 1;
console.log(a, 8 in a, a.indexOf(undefined), a[8]);
const n = Number('4'), many = new Array(n).fill(-1);
for (let i = 0; i < 6; i++) many[i] = (many[i] ?? 100) + i;
console.log(many);
for (const bad of [-1, 1.5, NaN, 2 ** 32, Infinity]) {
  try { console.log(new Array(bad).fill(0).length); } catch (err) { console.log(err.name, err.message); }
}
for (const other of ['3', null, true, undefined, [1, 2]]) console.log(new Array(other).fill(7), Array(other).fill('q').length);
const make = (k, v) => new Array(k).fill(v);
console.log(make(2, 1), make(3, 'a'), make('2', { z: 1 }), make(1.0, 2.5));
const same = new Array(3).fill([]);
same[0].push(1);
console.log(same, same[0] === same[2]);
const lists = Array.from({ length: 3 }, () => new Array(3).fill(false));
lists[1][1] = true; lists[2][3] = true;
console.log(lists.map((r) => r.map(Number).join('')).join('|'), lists[0][3], lists[2].length);
let order = '';
const note = (x) => { order += x; return 3; };
console.log(new Array(note('a')).fill(note('b')).length, order);
try { new Array(-note('c')).fill(note('d')); } catch (err) { console.log(err.message, order); }
const total = new Array(100).fill(1), sums = new Array(101).fill(0);
for (let i = 0; i < 100; i++) sums[i + 1] = sums[i] + total[i];
console.log(sums[100], sums[101], new Array(3).fill(0, 1), new Array(3).fill(1).map((x, i) => x * i), [...new Array(2).fill('k')].join('-'));
const grown = new Array(2).fill(1);
grown.length = 4; grown[3] = 2.5;
console.log(grown, grown[2], new Array(3).fill(-0).map((x) => Object.is(x, -0)));
const refs = new Array(2000).fill({ v: 1 });
for (let i = 0; i < 2000; i += 3) refs[i] = { v: i };
let keep = [];
for (let i = 0; i < 200; i++) { const t = new Array(100).fill('p' + i); if (i % 50 === 0) keep.push(t); }
console.log(refs.reduce((s, r) => s + r.v, 0), keep.map((t) => t[99]).join());
