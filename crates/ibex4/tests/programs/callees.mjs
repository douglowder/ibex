// Built-in functions that are called in unusual ways: as values, with arguments from an array, through `call` and
// `apply`, or where the same call can reach functions of the program.
class List { constructor(a) { this.a = a; } map(f) { return [f(this.a[0], 0, this)]; } filter(f) { return f(this.a[0]) ? [1] : []; } slice(n) { return new List(this.a.slice(n)); } }
const both = [[1, 2, 3], new List([10, 20])];
for (const o of both) console.log(o.map((x) => x + 1), o.filter((x) => x > 1), o.slice(1));
for (const o of both) { const r = o.map((x) => x * 2); r.push(7); console.log(r, r[0] + 1, r.length); }
for (const o of both) console.log(o.map((x) => x / 4), o.map((x) => 's' + x), o.map((x) => ({ x })).map((y) => y.x), o.map((x) => x > 1 ? x : null));
const m = both.length > 1 ? [].map : [].filter; console.log(m.call([1, 2, 3], (x) => x + 1));
const g = both.length > 5 ? Math.max : Math.min; console.log(g(3, 1, 2));
const fs = [Math.sqrt, (x) => x + 1, String, parseInt]; console.log(fs.map((f) => f(16)));
const s = both.length > 1 ? 'a-b' : [1]; console.log(s.concat('c'), s.indexOf('b'), s.slice(1), s.includes('b'));
for (const x of ['b,a', ['b', 'a']]) console.log(x.concat(['q']), x.indexOf('a'), x.slice(0, 1), x.at(-1), x.length);
const lists = [[1, 2], [3]]; const r = [0].concat(...lists); console.log(r[1] + r[2], r);
const args = [1, 3]; const part = [5, 6, 7, 8].slice(...args); console.log(part[0] + 1, part);
const u = [1, 2, 3].map(...[(x) => x * 2]); console.log(u);
const w = [4, 5, 6]; const cut = w.splice(...[0, 2]); console.log(cut[0] + cut[1], w);
const e = Object.entries(...[{ a: 1 }]); console.log(e[0][0], e[0][1] + 1);
const k = Object.keys(...[{ a: 1 }]); console.log(k[0] + '!');
for (const a of [[1, 2], new Int32Array([3, 4])]) { a.forEach((x) => console.log(x + 1)); console.log(a.length, a.indexOf(4), a.join('-')); }
const t = 'a,b'.split(...[',']); console.log(t[0] + t[1], t.length);
const ar = Array(...[3, 4]); console.log(ar[0] + ar[1]);
let d = 1; while (d < 4) { console.log([1, [2, [3, [4]]]].flat(d)); d++; }
const ks = [{ a: 1 }, { b: 2, c: 3 }].map(Object.keys); console.log(ks[1][0] + ks[1][1], ks.length, ks);
const vs = [{ a: 1 }, { b: 2, c: 3 }].map(Object.values); console.log(vs[1][0] + vs[1][1], vs);
const en = [{ a: 1 }, { b: 2, c: 3 }].map(Object.entries); console.log(en[1][0][0], en[1][1][1] + 1);
const sl = [].slice.call([1, 2, 3], 1); console.log(sl[0] + sl[1], sl);
const mp = [].map.call([1, 2, 3], (x) => x + 1); console.log(mp[0] + mp[1], mp);
const cc = [].concat.apply([], [[1, 2], [3]]); console.log(cc[0] + cc[2], cc);
const fc = [].filter.call([1, 2, 3], (x) => x > 1); console.log(fc[0] + 1, fc);
Promise.resolve({ a: 1, b: 2 }).then(Object.values).then((v) => console.log(v[0] + v[1], v));
Promise.resolve('[1,2]').then(JSON.parse).then((v) => console.log(v[0] + v[1], v));
const srt = [3, 1, 2]; const back = [].sort.call(srt, (a, b) => a - b); console.log(back === srt, srt[0] + srt[1]);
const fr = [[1, 2], [3]].map((l) => Array.from(l)); console.log(fr[0][1] + fr[1][0]);
const mm = [[3, 1], [4, 9]].map((l) => Math.max(...l)); console.log(mm[0] + mm[1]);
const o = { m: [].slice, a: [1, 2, 3] }; const q = o.a.slice === o.m; console.log(q, o.m.call(o.a, 1)[0] + 1);
const pick = [Math.floor, Math.ceil, Math.abs]; console.log(pick.map((f) => f(-1.5)), pick[1](2.2));
const strs = ['a b', 'c']; console.log(strs.map((s) => s.split(' ')).map((l) => l.length), strs.flatMap((s) => s.split(' ')));
const ff = ['1', '2', '3'].map(Number); console.log(ff[0] + ff[1]); console.log(['1', '2', '3'].map(parseInt)); console.log(['a', 'b'].map(String).join(''));
const big = []; for (let i = 0; i < 100; i++) big.push(i); const all = [].concat(...[big, big]); console.log(all.length, all[150] + 1, String.fromCharCode(...[72, 105]));
const ex = [[1, 2], ['a', 'b']].map((l) => l.concat(...[l])); console.log(ex, ex[0][3] + 1);
