// Numbers at the edges of what 32-bit and 64-bit integers and doubles hold.
const M = 9007199254740991, T = new Int32Array(8), Z = new Float64Array(16);
T[1] = 6; T[2] = 3; T[3] = 2; T[4] = 2147483647; T[5] = -2147483648;

// Loops that end just past the smallest or largest 32-bit integer.
function down(q, step) { let n = 0; for (let i = -2147483641; i >= -2147483648; i -= 7) { q += i / q; n++; } for (let i = -2147480000; i >= -2147483648; i -= step) n++; return [n, q]; }
function up(q) { let n = 0; for (let i = 2147483641; i <= 2147483647; i += 3) n += i % 5; for (let i = 2147483605; i < 2147483640; i += 7) { if (i < q) break; n++; } return n; }
console.log(down(-32, 1000), down(3, 999), up(0), up(3e9));

// Sums beyond 2^53 are rounded, whatever is done with them.
const low = (q) => M + q | 0, high = (q) => (M + q) >>> 0, some = (q) => (M + q) & 7, minus = (q) => q + -M | 0;
console.log(low(T[1]), low(T[2]), high(T[1]), some(T[1]), some(T[2]), minus(-128), minus(31), minus(0.5), minus(2 ** 60));
const lt = (a, b) => M + a < M + b, eq = (a, b) => M + a === M + b, one = (a) => M + a === M + 1, below = (a) => M + a <= 9007199254740992, neg = (a) => -M - a < -9007199254740992;
console.log(lt(T[3], T[2]), lt(1, T[3]), eq(T[3], 1), eq(T[2], T[3]), one(T[3]), one(T[2]), below(T[3]), below(T[2]), neg(T[3]), neg(T[2]));

// Counting up from there doesn't get anywhere.
function twice(q) { for (let i = 0; i < 2; i++) for (let k = 0; k < 16; k++) q++; return q; }
function often(q, n) { for (let i = 0; i < n; i++) q++; return q; }
function back(q, n) { for (let i = 0; i < n; i++) q--; return q; }
function big(q, n) { for (let i = 0; i < n; i++) q += 3; return q; }
console.log(twice(9007199254740992), twice(100), twice(9007199254740980), often(9007199254740992, 5), often(9007199254740985, 30), often(3, 9), back(-9007199254740990, 9), back(5, 9), big(9007199254740900, 100), big(M, 7));
const loops = [1, 2, 3].map((x) => { let s = M - 20; for (let i = 0; i < 40; i++) { s += x; if (s % 2 === 0) s -= 1; } return s; });
console.log(loops);

// Totals that start with something that isn't whole.
function from(q, n) { for (let i = 0; i < n; i++) q += i * 0 | 0; return q; }
function restart(n) { let q = 0; const out = []; for (let i = 0; i < n; i++) { q = 1 / Z[i & 15]; for (let k = 0; k < 8; k++) q += k * 0 | 0; out.push(q); } return out.join(); }
console.log(from(NaN, 3), from(Infinity, 9), from(-0, 0), 1 / from(-0, 0), 1 / from(-0, 2), from(0.5, 4), from(M, 4), restart(3));

// The low half of a sum that needs 33 bits.
const wrap = (q) => (q + 1 | 0) > 1 ? 1 : q;
function* keeps(q) { if ((q + 1 | 0) > 1) q = 1; yield q & 15; }
console.log(wrap(8), wrap(2147483647), wrap(T[4]), wrap(T[5]), [...keeps(8), ...keeps(2147483647), ...keeps(T[4]), ...keeps(-2147483648)]);
const small = (a, b) => [a + b | 0, a - b | 0, a * b | 0, Math.imul(a, b), a + b, a - b, a * b, (a + b) >> 1, (a + b) >>> 1, -a | 0, -a, Math.abs(a)];
console.log(small(T[4], T[4]).join(), small(T[5], T[4]).join(), small(T[5], T[5]).join(), small(T[4], -1).join());

// The first integer that doubles don't hold, reached in every way there is, and what comes after it.
const TOP = 9007199254740992, sure = (n, m) => (n > m ? m : n);
function counts(q, s) { let up = q, down = -q, some = q, both = q; for (let i = 0; i < s.length; i++) { up++; down--; const c = s.charCodeAt(i); if (c === 97) some++; if (c === 98) both++; else both--; } return [up, down, some, both]; }
for (const q of [0, 5, TOP - 6, TOP - 2, TOP - 1, TOP]) console.log(counts(q, 'aab.aabba'), counts(q, 'bbbb'), counts(q, ''));
function product(a, b) { const x = sure(a | 0, 321), y = Math.min(b, 28059810762433); return [x * y, x * -y, x * y + 1, x * y - 1, -(x * y) - 1]; }
console.log(product(321, 28059810762433), product(320, 28059810762433), product(3, 5), product(-321, 28059810762433));
function plus(a, b) { const x = Math.max(-TOP, Math.min(TOP, Math.trunc(a))), y = b & 1; return [x + y, x - y, y - x, y + x, x + y + y, x + y - y, x - y + y, (x + y) % 1000, (x + y) / 2, x + y === x, x + y > x, x + y | 0, `${x + y}`]; }
for (const a of [TOP, TOP - 1, TOP - 2, -TOP, 1 - TOP, 0, 7]) console.log(plus(a, 1).join(), plus(a, 0).join());
class Meter { constructor(n) { this.n = n; this.low = -n; } tick(s) { for (const c of s) { this.n++; if (c === 'a') this.low--; } return this.n; } }
for (const q of [0, TOP - 3]) { const m = new Meter(q); console.log(m.tick('aba'), m.tick('bb'), m.n, m.low); }
const seen = new Map([['x', TOP - 2]]); for (const w of 'x y x x y x'.split(' ')) { const e = seen.get(w); seen.set(w, e === undefined ? 1 : e + 1); } console.log([...seen]);
let total = TOP - 4; const bump = (k) => { if (k & 1) total++; return total; }; for (let i = 0; i < 12; i++) bump(i); console.log(total, bump(1), bump(2));
function* upward(n) { while (true) yield n++; } for (const x of upward(TOP - 2)) { if (x >= TOP) { console.log(x); break; } }
function scan(s, i) { let c; do { c = s.charCodeAt(++i); } while (c >= 97); return i; } console.log(scan('abc def', 0), scan('abc def', 4), scan('abc', TOP - 1), scan('abc', TOP), scan('', -1));

// More comparisons in one condition than there are registers for their operands.
function sorted(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t, u, v, w, x, y, z, A, B, C, D, E, F, G, H, I, J) { return a < b && c < d && e < f && g < h && i < j && k < l && m < n && o < p && q < r && s < t && u < v && w < x && y < z && A < B && C < D && E < F && G < H && I < J ? 'yes' : 'no'; }
function either(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t, u, v, w, x, y, z, A, B, C, D, E, F, G, H, I, J) { if (a === b || c === d || e === f || g === h || i === j || k === l || m === n || o === p || q === r || s === t || u === v || w === x || y === z || A === B || C === D || E === F || G === H || I === J) return 'some'; return 'none'; }
function near(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t, u, v, w, x, y, z, A, B, C, D, E, F, G, H, I, J) { return !(a > b || c > d || e > f || g > h || i > j || k > l || m > n || o > p || q > r || s > t || u > v || w > x || y > z || A > B || C > D || E > F || G > H || I > J) && a !== J; }
for (let at = -1; at < 36; at++) { const l = Array.from({ length: 36 }, (_, k) => (k === at ? k + (k & 1 ? -1 : 1) : k) | 0), d = l.map((x) => x + 0.5); console.log(at, sorted(...l), either(...l), near(...l), sorted(...d), either(...d), near(...d)); }
{
  function all(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t, u, v, w, x, y, z, A, B, C, D) { return ((a < b) & (c < d) & (e < f) & (g < h) & (i < j) & (k < l) & (m < n) & (o < p) & (q < r) & (s < t) & (u < v) & (w < x) & (y < z) & (A < B) & (C < D)) ? 'yes' : 'no'; }
  const l = Array.from({ length: 30 }, (_, k) => k | 0); console.log(all(...l)); l[7] = 0; console.log(all(...l));
}
