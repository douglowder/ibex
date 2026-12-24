// What a pattern leaves over when some of its keys are only known at run time.
let out = []; const log = (x, v) => { out.push(x); return v; };
const t = (n, f) => { out = []; let r; try { r = JSON.stringify(f()); } catch (e) { r = e.name + ': ' + e.message; } console.log(n, out.join(), r); };
const drop = (o, k) => { const { [k]: gone, ...rest } = o; return [gone, rest]; };
const two = (o, k, l) => { const { [k]: x, a, [l]: y = 'none', ...rest } = o; return [x, a, y, rest]; };
const from = { a: 1, b: 2, c: { d: 3 }, d: 'four', 5: 'five', 1: 'one' };
for (const k of ['a', 'b', 'zz', 5, '5', 1.5, 'c', { toString: () => 'd' }, undefined, true]) t(1, () => drop(from, k));
for (let i = 0; i < 20; i++) t(2, () => drop(from, ['a', 'b', 'c', 'd'][i % 4]));
for (const [k, l] of [['b', 'c'], ['zz', 'd'], ['a', 'a'], [1, 5], ['d', { toString: () => log('conv', 'b') }]]) t(3, () => two(from, k, l));
t(4, () => drop({ get a() { return log('a', 1); }, get b() { return log('b', 2); }, get c() { return log('c', 3); } }, 'b'));
t(5, () => two({ get a() { return log('a', 1); }, get b() { return log('b', 2); }, get c() { return log('c', 3); }, get d() { return log('d', 4); } }, 'b', 'd'));
t(6, () => drop([1, 2, 3], 1)); t(7, () => drop('text', 1)); t(8, () => drop(5, 'a')); t(9, () => drop(null, 'a')); t(10, () => drop(undefined, { toString: () => log('no', 'a') }));
class P { constructor(x) { this.x = x; this.y = [x]; } get g() { return 1; } m() {} } class Q extends P { z = 1; }
t(11, () => drop(new P(1), 'x')); t(12, () => drop(new Q(2), 'y')); t(13, () => { const [, r] = drop(new Q(2), 'x'); r.x = 5; r.more = 6; delete r.z; return [r, r instanceof Q, Object.keys(r)]; });
const table = {}; for (let i = 0; i < 100; i++) table['k' + i] = i;
t(14, () => { const [x, r] = drop(table, 'k50'); return [x, Object.keys(r).length, 'k50' in r, r.k51, Object.keys(table).length]; });
t(15, () => { const { [`k${7}`]: x, k8, ...r } = table; return [x, k8, Object.keys(r).length, 'k7' in r, 'k8' in r, r.k9]; });
t(16, () => { let r = table; for (let i = 0; i < 100; i += 3) { const { ['k' + i]: x, ...rest } = r; r = rest; } return Object.keys(r).join(); });
t(17, () => { const o = {}; let k = 'a'; ({ [k]: o.x, ...o.rest } = from); return o; });
t(18, () => { const f = ({ [log('k', 'a')]: x = log('d', 9), ...r }) => [x, r]; return [f(from), f({}), f({ b: 1 })]; });
t(19, () => { const e = new TypeError('m'); e.a = 1; e.b = 2; return drop(e, 'a'); });
t(20, () => { const o = JSON.parse('{"a":1,"b":[2],"c":null}'); return [drop(o, 'b'), drop(o, 'q')]; });
t(21, () => { const s = Object.freeze({ a: 1, b: 2 }), [, r] = drop(s, 'a'); r.b = 3; r.c = 4; return r; });
t(22, () => { const o = Object.defineProperty({ a: 1, b: 2 }, 'h', { value: 3 }); return drop(o, 'a'); });
t(23, () => { const o = { __proto__: null, a: 1, b: 2 }; return drop(o, 'a'); });
// Many times with other keys each time, and with one of two keys that are known.
t(24, () => { let wrong = 0; const ks = ['a', 'b', 'c', 'd', 'zz']; for (let i = 0; i < 2000; i++) { const k = ks[i % 5], l = ks[(i * 7 + (i >> 3)) % 5], r = two(from, k, l)[3]; for (const n of ['b', 'c', 'd']) if (n in r === (n === k || n === l)) wrong++; } return wrong; });
const either = (i) => { const o = { p: i, q: [i], r: 'r' + i }, { [i % 2 ? 'p' : 'q']: x, ...rest } = o; return rest; }; t(25, () => [either(0), either(1), either(2), Object.keys(either(3)).join(), 'q' in either(4)]);
