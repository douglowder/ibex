// Whole numbers that compiled code keeps in integers around a loop: signs of zero, halves below zero, the end of what
// doubles count exactly, and what a test says about a number.
const show = (x) => (Object.is(x, -0) ? "-0" : String(x));
const a = [5, 3, 9, 1, 7, 2, 8, 4, 6], out = [];
const say = (name, ...x) => out.push(name + ": " + x.map(show).join(" "));
// Nothing less nothing keeps the first one's sign.
function less(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { const x = -(i % 3), y = i % 3; z = x - y; t += a[z + 4] + a[4 - z] + a[z + 5]; } return [z, t]; }
function plus(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { const x = -(i % 3), y = -(i % 2); z = x + y; t += a[z + 4] + a[4 - z] + a[z + 5]; } return [z, t]; }
function mixed(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { const x = -(i % 3), y = i % 2; z = x + y; t += a[z + 4] + a[4 - z] + a[z + 3]; } return [z, t]; }
function times(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { z = (i % 3) * -2; t += a[z + 4] + a[4 - z] + a[z + 5]; } return [z, t]; }
function product(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { const x = (i % 5) - 2, y = (i % 3) - 1; z = x * y; t += a[z + 4] + a[4 - z] + a[z + 2]; } return [z, t]; }
function least(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { z = Math.min(-(i % 3), i % 2); t += a[z + 4] + a[4 - z] + a[z + 5]; } return [z, t]; }
function most(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { z = Math.max(-(i % 3), -(i % 2)); t += a[z + 4] + a[4 - z] + a[z + 5]; } return [z, t]; }
function rest(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { const x = 3 - i; z = x % 3; t += a[z + 4] + a[4 - z] + a[z + 5]; } return [z, t]; }
for (let n = 1; n < 9; n++) for (const f of [less, plus, mixed, times, product, least, most, rest]) say(f.name + n, ...f(a, n));
// Halves of numbers below zero, rounded down and cut off.
function down(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { const x = 5 - i * 3; z = Math.floor(x / 2); t += a[z + 6] ?? 100; t += a[4 - z] ?? 1000; } return [z, t]; }
function cut(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { const x = 5 - i * 3; z = Math.trunc(x / 2); t += a[z + 6] ?? 100; t += a[4 - z] ?? 1000; } return [z, t]; }
function fourth(a, n) { let z = 0, t = 0; for (let i = 0; i < n; i++) { const x = 7 - i * 5; z = Math.floor(x * 0.25); t += a[z + 6] ?? 100; t += a[4 - z] ?? 1000; } return [z, t]; }
for (let n = 1; n < 7; n++) for (const f of [down, cut, fourth]) say(f.name + n, ...f(a, n));
// Beyond 2 ** 53 a step changes nothing, so the number before the last one may be the last one too.
function stuck(list, i, n) {
  let hits = 0, k = 0;
  while (n-- > 0) {
    const y = i + 1;
    hits += (list[i] ?? 1) + (list[y] ?? 2) + (list[i + 2] ?? 3) + (list[y + 2] ?? 4) + (list[i - 1] ?? 5) + (list[y - 3] ?? 6);
    if (y === 9007199254740992) { const w = y - i; if (w === 0) k++; if (w === 1) k += 10; hits += (list[w] ?? 3) + (list[w + 1] ?? 3); }
    i = y === 3 ? 9007199254740985 : y;
  }
  return [i, hits, k];
}
for (const n of [3, 8, 9, 10, 20]) say("stuck " + n, ...stuck(a, 0, n), ...stuck(a, 0.5, n));
say("stuck", ...stuck(a, 1, 14), ...stuck(a, 2, 12), ...stuck(a, 9007199254740980, 20), ...stuck(a, 9007199254740992, 3));
// The lower half of a number may be small when the number isn't. The first test is in a loop of its own.
function halves(list, x, n) {
  let t = 0, k = 0;
  while (n-- > 0) {
    const y = x + 1;
    t += (list[x] ?? 1000) + (list[y] ?? 3000);
    if ((y | 0) < 5) { const w = y + 1; if (w > 1000) k++; t += (list[w] ?? 100) + (list[w + 1] ?? 200); }
    x = y;
  }
  return [t, k, x];
}
for (const x of [0, 1, 3, 7.5, 2147483644, -2147483648, 1e300, -1e300]) say("halves " + x, ...halves(a, x, 12));
say("halves", ...halves(a, -5, 12), ...halves(a, 2147483645, 9), ...halves(a, 0.5, 3), ...halves(a, 2147483600, 60));
// One of two tests is true, and it needn't be the first.
function either(list, x, y, n) {
  let t = 0, k = 0;
  while (n-- > 0) {
    if (x < 3 || y < 3) { const w = x + 1, v = y + 1; if (w > 5) k += 10; if (v > 5) k += 1; t += (list[w] ?? 100) + (list[v] ?? 1000); }
    t += (list[x] ?? 7) - (list[y] ?? 9);
    x = x + 1; y = y - 1;
  }
  return [t, k, x, y];
}
for (const [x, y] of [[0, 8], [8, 0], [4, 4], [1, 12], [6, 5], [0.5, 7], [7, 2.5]]) say("either " + x + " " + y, ...either(a, x, y, 7));
say("either", ...either(a, 1, 1, 9));
// A choice between a number and a limit.
function clamp(list, x, n) {
  let t = 0, k = 0;
  while (n-- > 0) {
    const z = x < 5 ? x : 5, y = x > 4 ? x : 4;
    if (z < 3) k++;
    if (y > 6) k += 100;
    t += (list[z] ?? 1000) + (list[y] ?? 10000) + (list[x] ?? 5000);
    x = x + 1;
  }
  return [t, k, x];
}
for (const x of [-3, 0, 2.5, 5, 9]) say("clamp " + x, ...clamp(a, x, 6));
say("clamp", ...clamp(a, 1, 12));
// Zero if something else is zero.
function zero(p, q, y) { return p === 0 && q > 3 ? 0 : y; }
function zeros(a, b) { let t = 0; for (let i = 0; i < a.length; i++) { const p = b[i], q = a[i], y = a[a.length - 1 - i]; t = t * 3 + (p === 0 && q > 3 ? 0 : y); } return t; }
say("zero", zeros(a, [0, 0, 0, 1, 1, 0, 0, 1, 0]), zeros(a, [1, 0, 1, 0, 0, 0, 1, 1, 0]), zero(0, 4, 7), zero(1, 4, 7), zero(0, 3, 7));
// Powers of numbers that are written out, and the same ones worked out when the program runs.
{
  const hide = (x) => [x, "?"].at(0), powers = (...x) => say("powers", ...x);
  powers(2 ** 53, 3 ** 33, 3 ** 34, 10 ** 15, 10 ** 16, 7 ** 1, 2 ** 0, 0 ** 0, 0 ** 5, 1 ** 64, 2 ** -1, 2 ** 64, 1.5 ** 2, (-2) ** 3, (-3) ** 2, (-1) ** 63, (-1) ** 64, (-0) ** 3, (-0) ** 2, 94906267 ** 2, 94906265 ** 2);
  powers(hide(2) ** 53, hide(3) ** 33, hide(3) ** 34, hide(10) ** 15, hide(10) ** 16, hide(7) ** 1, hide(2) ** 0, hide(0) ** 0, hide(0) ** 5, hide(1) ** 64, hide(2) ** -1, hide(2) ** 64, hide(1.5) ** 2, hide(-2) ** 3, hide(-3) ** 2, hide(-1) ** 63, hide(-1) ** 64, hide(-0) ** 3, hide(-0) ** 2, hide(94906267) ** 2, hide(94906265) ** 2);
  powers(Math.pow(2, 53), Math.pow(3, 33), Math.pow(3, 34), Math.pow(-2, 3), Math.pow(0, 0), Math.pow(5), Math.pow(2, 10, 3), Math.pow(2, NaN), Math.pow(1, Infinity));
  const K = 2 ** 10, M = K ** 2, list = [5, 6, 7, 8];
  let t = 0;
  for (let i = 0; i < 4; i++) { t += list[i % 2 ** 2] * K; if (i * M >= 3 * 2 ** 20) t += 0.5; }
  powers(K, M, t, 2 ** 31 | 0, 2 ** 32 >>> 0, 2 ** 31 - 1 | 0, 1 / (0 ** 3));
}
console.log(out.join("\n"));
