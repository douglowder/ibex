// Running totals of whole numbers. Up to 2^53 an integer gives the same total as a double, and past that it doesn't,
// so what matters is where totals start, how fast they grow, and what else reads them.
const ints = [], small = [], big = [];
for (let i = 0; i < 1000; i++) { ints.push((i * 7919) % 1009 - 500); small.push(i & 7); big.push(i % 2 ? 2147483647 - i : -2147483648 + i * 3); }
const typed = new Int32Array(big), bytes = new Uint8Array(ints), words = new Uint32Array(big.map((x) => x >>> 0));
const bits = (x) => Object.is(x, -0) ? '-0' : String(x);

function total(list, from) { let s = from; for (let i = 0; i < list.length; i++) s += list[i]; return s; }
function each(list, from) { let s = from; for (const x of list) s += x; return s; }
function down(list, from) { let s = from; for (let i = list.length - 1; i >= 0; i--) s -= list[i]; return s; }
function some(list, from) { let s = from, n = 0; for (let i = 0; i < list.length; i++) { if (list[i] > 0) { s += list[i]; n++; } else s -= 1; } return [bits(s), n]; }
const starts = [0, -0, 1, -1, 0.5, 0.1, 2 ** 31, -(2 ** 31), 2 ** 52, 2 ** 52 + 1, 2 ** 53 - 1, 2 ** 53, 2 ** 53 + 2, -(2 ** 53), 2 ** 60, 1e300, NaN, Infinity, -Infinity, 4503599627370495.5];
for (const from of starts) {
  console.log(bits(from), bits(total(ints, from)), bits(each(small, from)), bits(down(ints, from)), some(big, from), bits(total(big, from)));
  console.log(bits(total(typed, from)), bits(total(bytes, from)), bits(total(words, from)), bits(down(words, from)), bits(down([], from)), bits(down([0], from)), bits(total([0, 0], from)));
}

// Numbers of turns from none to many, and tests at the top and at the bottom.
function upto(n) { let s = 0; for (let i = 0; i < n; i++) s += i; return s; }
function bottom(from, n) { let i = from, s = 0; do { s += i; i = (i + 1) | 0; } while (i < n); return [s, i]; }
function steps(n, k) { let s = 0, t = 0; for (let i = n; i > 0; i -= k) { s += i * 1000; t -= i; } return [s, t]; }
for (const n of [-1, 0, 1, 2, 3, 4, 17, 1000, 100000]) console.log(n, upto(n), bottom(3, n), bottom(0, n), steps(n, 1), steps(n, 7));
console.log(bottom(2147483640, 5), bottom(2147483640, 2147483645));
function squares(n) { let s = 0; for (let i = 0; i < n; i++) s += (i * i) | 0; return s; }
function products(n) { let s = 0; for (let i = 0; i < n; i++) s += i * i; return s; }
function mixed(n) { let s = 0; for (let i = 0; i < n; i++) s += i % 3 ? i : i / 2; return s; }
console.log(squares(70000), products(70000), products(300000), mixed(101), squares(3));

// Loops in loops: the whole nest, or only the inner one.
function pairs(n, m) { let s = 0; for (let i = 0; i < n; i++) for (let j = 0; j < m; j++) s += i ^ j; return s; }
function fixed() { let s = 0; for (let i = 0; i < 30; i++) for (let j = 0; j < 40; j++) s += i ^ (j * 2); return s; }
function between(n) { let s = 0, t = 0; for (let i = 0; i < n; i++) { let u = 0; for (let j = 0; j < i; j++) { u += j; s += u & 3; } t += u; s += t % 5; } return [s, t]; }
function table(rows) { let s = 0; for (const r of rows) for (const x of r) s += x; return s; }
console.log(pairs(7, 9), pairs(100, 0), pairs(0, 5), pairs(300, 200), fixed(), between(5), between(200), table([ints, small, [], big]), table([[1], [2, 3]]));

// Totals that something else reads on the way, and more than one of them.
function peaks(list) { let s = 0, top = -Infinity, at = 0; for (let i = 0; i < list.length; i++) { s += list[i]; if (s > top) { top = s; at = i; } } return [s, top, at]; }
function reset(list) { let s = 0, best = 0; for (let i = 0; i < list.length; i++) { s += list[i]; if (s < 0) s = 0; if (s > best) best = s; } return [s, best]; }
function kept(list) { const out = []; let s = 0; for (let i = 0; i < list.length; i++) { s += list[i]; out.push(s); } return out.slice(-3).concat(out.length); }
function until(list, end) { let s = 0; for (let i = 0; i < list.length; i++) { s += list[i]; if (s > end) return [i, s]; } return ['none', s]; }
function average(list) { let s = 0, a = 0; for (let i = 0; i < list.length; i++) { s += list[i]; a += s / (i + 1); } return [s, a]; }
function swap(list) { let a = 0, b = 0; for (let i = 0; i < list.length; i++) { const t = a + list[i]; a = b; b = t; } return [a, b]; }
function doubling(n) { let s = 1; for (let i = 0; i < n; i++) s += s; return s; }
function grow(n) { let s = 1, t = 0; for (let i = 0; i < n; i++) { t += s; s += t; } return [s, t]; }
for (const l of [ints, small, big, [], [5]]) console.log(peaks(l), reset(l), kept(l), until(l, 40), average(l), swap(l));
console.log(doubling(70), grow(20), grow(60));

// Exceptions and generators in between.
function thrown(list) { let s = 0; try { for (let i = 0; i < list.length; i++) { s += list[i]; if (i === 9) null.x; } } catch { return s; } return -s; }
function caught(list) { let s = 0, n = 0; for (let i = 0; i < list.length; i++) { try { s += list[i]; if (i % 4 === 1) throw i; s += 2; } catch (e) { n += e; } } return [s, n]; }
function* gen(n) { for (let i = 0; i < n; i++) yield [i, i * 2]; }
function drawn(n) { let s = 0; for (const [a, b] of gen(n)) s += a ^ b; return s; }
console.log(thrown(ints), thrown(big), thrown([1]), caught(ints), caught(big), drawn(0), drawn(1), drawn(2000));
let outer = 0; for (let r = 0; r < 30; r++) for (const [a, b] of gen(200)) outer += a ^ b; console.log(outer);
let seen = 0; const count = (list) => { for (let i = 0; i < list.length; i++) seen += list[i]; return seen; }; console.log(count(ints), count(big), count(typed), seen);
const cell = () => { let s = 0; const add = (l) => { for (let i = 0; i < l.length; i++) s += l[i]; }; add(ints); add(big); return s; }; console.log(cell());

// Zero turns leave -0 as it is. Many turns go past 2^53, where the test before the loop has to choose doubles.
function minus(list) { let s = -0; for (let i = 0; i < list.length; i++) s += list[i]; return bits(s); }
function sink(n) { let s = -0; for (let i = 0; i < n; i++) s += i & 0; return bits(s); }
console.log(minus([]), minus([0]), minus([-0]), minus(ints), sink(0), sink(1), sink(9));
function many(n) { let s = 1; for (let i = 0; i < n; i++) s += 2147483647 - (i & 1); return s; }
for (const n of [0, 3, 2000000, 5000000, 5000001]) console.log(n, many(n));
