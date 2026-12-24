// Lists and texts copied into objects, where their positions become names, and objects copied into lists.
const show = (...x) => console.log(...x), or = (c, a, b) => (c ? a : b);
const a = { ...['a', 'b', 'c'] }; show(a, a[0], a['1'], a[3], Object.keys(a), a.length);
const b = { x: 1, 1: 'one', ...[10, 20.5, , 40], y: 2 }; show(b, b[1], b[2], b.x, b.y, 2 in b, 3 in b, Object.entries(b));
const c = { ...'text', ...null, ...undefined, ...7, ...true, ...'' }; show(c, c[2], c.length);
const d = { ...'añ😀' }; show(d, Object.keys(d).length, d[1]);
const e = { ...new Uint8Array([7, 8]), ...new Float64Array([0.5]) }; show(e, e[0] + e[1]);
const named = Object.assign([1, 2], { name: 'list' }); const f = { ...named }; show(f, f.name, f[1]);
for (const v of [[1, 2], { a: 1 }, 'xy', null, 5, new Map([[1, 2]]), new Set(['s']), [], [[3]]]) { const o = { before: 0, ...v, after: v?.length }; show(o, o[0], o.a, Object.keys(o).join()); }
const { 0: first, ...rest } = ['p', 'q', 'r']; show(first, rest, rest[1], rest[0], Object.keys(rest));
const { length, ...letters } = 'word'; show(length, letters, letters[3]);
const { x = 'none', ...all } = or(rest[1] === 'q', [1, { deep: true }], { x: 2, y: 3 }); show(x, all, all[1]?.deep, all.y);
const copy = (v) => ({ ...v }), merged = (...l) => l.reduce((o, v) => ({ ...o, ...v }), {}); show(copy([1]), copy({ q: 1 }).q, copy('z')[0], merged([1, 2], { 1: 'b' }, 'c', { k: [4] }));
// The other way round, and with assignments.
const g = Object.assign([1, 2, 3], { 0: 'x', 5: 'y' }); show(g[0] + 1, g.length, g, g[4]);
const h = Object.assign([1, 2, 3], { 1: 2.5, name: 'h' }); show(h[1] * 2, h.name, h);
const i = Object.assign([1, 2, 3], ['a'], [, 'b'], 'z'); show(i, i[0], i[1].length);
const names = ['0', 'k'], src = {}; for (const n of names) src[n] = n + '!'; const j = Object.assign([7, 8], src); show(j[0] + 1, j.k, j);
const k = Object.assign({}, ['a', 'b'], { 1: 'c' }, 'd'); show(k, k[0], k[1], k[2]);
const l = Object.assign({ n: 1 }, or(k[0] === 'd', [true], null)); show(l, l[0], l.n);
const m = Object.assign(new Uint8Array(3), [1, 256, '3']); show(m, m[1]);
const n = Object.assign([1, 2, 3], { length: 1 }); show(n, n.length, n[1]);
class P { set 0(x) { this.got = [x]; } set 1(x) { this.got.push(x); } } const p = Object.assign(new P(), ['s', 't', 'u']); show(p, p.got, p[2]);
const q = Object.assign(Object.create(null), [1], 'ab'); show(q[0], q[1], Object.keys(q));
const shrinking = [1, 2, 3, 4], r = Object.assign({ set 1(x) { shrinking.length = 2; this.seen = x; } }, shrinking); show(r.seen, Object.keys(r), r[0], r[3]);
try { Object.assign(Object.freeze([1]), [2]); } catch (e) { show(e.name, e.message); }
show(JSON.stringify({ ...[1, [2]] }), Object.assign([], 'abc').join('-'), Object.entries({ ...['v'] }).flat());
for (let t = 0; t < 3; t++) { const o = { ...['p', 'q', 'r'].slice(t) }; let s = ''; for (const key in o) s += key + o[key]; show(s, Object.values(o).length); }
// Assigning asks the setters of the object that a literal has just made.
const mixed = {}; for (const k of [1, 0, 'k', 'a']) mixed[k] = k;
const seen = (o) => show(o.seen, Object.keys(o));
seen(Object.assign({ set 1(x) { this.seen = x; } }, { 1: 'one', 0: 'zero' })); seen(Object.assign({ set a(x) { this.seen = x; } }, { a: 'one', 0: 'zero' }));
seen(Object.assign({ set a(x) { this.seen = x; } }, mixed)); seen(Object.assign({ set 1(x) { this.seen = x; } }, mixed)); seen(Object.assign({ set 1(x) { this.seen = x; } }, ['p', 'q']));
try { Object.assign({ get a() { return 1; } }, { a: 2 }); } catch (e) { show(e.name, e.message); }
