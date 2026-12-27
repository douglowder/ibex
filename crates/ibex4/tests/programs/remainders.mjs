// Remainders by constants near what they divide, by powers of two, and powers of two.
const show = (...a) => console.log(...a);
const N = [0, -0, 1, -1, 2, -2, 3, -3, 0.5, -0.5, 2.5, -2.5, 7, 8, 1023, 1024, 4294967295, 4294967296, -4294967296, 2 ** 52 + 1, 2 ** 53, -(2 ** 53), 1e300, -1e300, 5e-324, -5e-324, Infinity, -Infinity, NaN];
const s = (x) => (Object.is(x, -0) ? '-0' : String(x));
for (const f of [(x) => x % 1, (x) => x % 2, (x) => x % 4, (x) => x % 1024, (x) => x % 4294967296, (x) => x % 0.5, (x) => x % -2, (x) => x % 3, (x) => 1 / (x % 2)]) show(N.map((x) => s(f(x))).join(' '));
show(N.map((x) => [x % 1 === 0, x % 2 === 0, x % 2 !== 0, x % 2 === 1, x % 8 === 0, -(x % 2) === 0, Math.abs(x % 2) === 1].map(Number).join('')).join(' '));
const I = Array.from({ length: 60 }, (_, i) => i * 37 - 1100);
show(I.map((i) => 2 ** i).join(' ')); show(I.map((i) => Math.pow(2, i)).join() === I.map((i) => 2 ** i).join());
for (const f of [(i) => 4 ** i, (i) => 8 ** (i >> 1), (i) => 16 ** (i >> 2), (i) => 1024 ** (i >> 3), (i) => 1 ** i, (i) => 0.5 ** i, (i) => 2048 ** (i >> 4), (i) => (-2) ** i, (i) => 6 ** (i >> 3)]) show(I.map((i) => f(i)).join(' '));
show([-1075, -1074, -1073, -1023, -1022, -1021, 1022, 1023, 1024, 2147483647, -2147483648].map((i) => [2 ** i, 4 ** i, 4 ** (i >> 1), 1024 ** ((i / 10) | 0)].join(' ')).join('\n'));
show([1.5, 2.5, NaN, undefined, '3'].map((i) => 2 ** i), 2 ** (I[3] & 31), 2 ** -(I[4] & 31));
let i = 0, seen = []; for (let k = 0; k < 40; k++) { seen.push(i); i = (i + 1) % 7; } show(seen.join(''));
let j = 5, t = []; for (let k = 0; k < 40; k++) { j = (j + 6) % 7; t.push(j); } show(t.join(''));
let a = 1, b = 0; for (const x of I) { a = (a + (x & 255)) % 65521; b = (b + a) % 65521; } show(a, b);
show(I.map((x) => ((x % 12) + 12) % 12).join(' '), I.map((x) => (((x % 5) + 5) / 5) | 0).join(''), I.map((x) => Math.floor(((x & 7) + 3) / 7)).join(''), I.map((x) => ((x & 15) + 1) % 16).join(' '));
const big = (x) => { let r = []; for (let k = 0; k < 9; k++) { x = (x + 6000000000) % 6000000007; r.push(x); } return r; }; show(big(5), big(5999999999));
const coll = (n) => { let c = 0; while (n !== 1) { n = n % 2 === 0 ? n / 2 : 3 * n + 1; c++; } return c; }; show(coll(27), coll(97), coll(2 ** 40), coll(837799));
const neg = []; for (let i = -13; i < 14; i++) neg.push([i % 4, i % -4, i % 5, 1 / (i % 3), (i % 3) * -1, i % 4 === 0, i % 4 < 0, i % 4 === -1, (i % 4) + 0, -(i % 7), (i % 4) | 0, Math.abs(i % 4), `${i % 4}`, Object.is(i % 4, -0), i % (i || 1), i % ((i & 3) - 5)].map(s).join()); show(neg.join('\n'));
const wrap = (i, n) => ((i % n) + n) % n; show([-7, -1, 0, 1, 7, 13].map((i) => [wrap(i, 7), wrap(i, 5), wrap(i * 1e10, 7), wrap(i, -3), wrap(i, 0)].join(' ')).join('\n'));
let lo = -2147483648; show(lo % -1, (lo | 0) % -1, (lo | 0) % 3, [lo, 5].map((x) => x % 7), [lo, -5].map((x) => (x | 0) % -1).map(s));
for (let i = -3; i <= 0; i++) { const z = i % 3; show(z ? 'yes' : 'no', z === 0, z || 'none', z ?? 'null', [z].includes(0), [z].indexOf(-0), new Set([z]).has(0), Math.max(z, 0), Math.min(z, 0), JSON.stringify(z), z > -1); }
// A missing Int32 element has no remainder. Check the sign of zero and evaluation of the divisor too.
let calls = 0;
function positive(i) { calls++; return (i & 7) + 1; }
function optional(a) {
  for (let i = -1; i <= a.length; i++) {
    const x = a[i], r = x % 3;
    show(s(r), r === 2, s(x % positive(i)), calls, s(x % 1), s(x % 0), s(x % -1));
  }
}
optional(new Int32Array([-2147483648, -6, -1, 0, 2, 3, 2147483647]));
optional(new Int32Array(0));
// For (2 ** 53 + 2) % 3, subtracting a separately rounded product would give 2 instead of 1.
// Multiples, adjacent doubles, ties, and divisors on both sides of the estimate test.
for (const x of [0, -0, 5e-324, -5e-324, 2.9999999999999996, -3, 3.0000000000000004, 14.999999999999998, 49,
  2147483646.9999998, 2147483647, 2 ** 53, -(2 ** 53), 2 ** 53 + 2, 13510798882111490, 2 ** 54, 1e300, Infinity, -Infinity, NaN]) {
  show(s(x % 3), s(x % 5), s(x % 7), s(x % 49), s(x % 2147483647));
}
