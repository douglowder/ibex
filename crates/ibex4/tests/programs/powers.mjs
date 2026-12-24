// Powers of all kinds.
let seed = 5; const random = (max) => { seed = (seed * 3877 + 29573) % 139968; return Math.floor((max * seed) / 139968); };
const xs = Array.from({ length: 400 }, () => random(100000) / 997 + 0.1);
const count = (f, g) => { let n = 0; for (const x of xs) if (f(x) !== g(x)) n++; return n; };
const loop = (x, n) => { let r = 1; while (n > 0) { if (n & 1) r *= x; x *= x; n >>= 1; } return r; };
const show = [];
show.push('2: ' + count((x) => x ** 2, (x) => x * x));
show.push('3: ' + count((x) => x ** 3, (x) => loop(x, 3)));
show.push('4: ' + count((x) => x ** 4, (x) => loop(x, 4)));
show.push('5: ' + count((x) => x ** 5, (x) => loop(x, 5)));
show.push('10: ' + count((x) => x ** 10, (x) => loop(x, 10)));
let k = 3; for (; k < 65; k += 4) { let v = 0; for (const x of xs) v = (v * 31 + (x ** k) % 1000 + Math.pow(1.01 + x / 1e4, k) * 7) % 1e6; show.push(k + ' ' + v); }
show.push('-1: ' + count((x) => x ** -1, (x) => 1 / x));
show.push('0.5: ' + count((x) => x ** 0.5, (x) => Math.sqrt(x)));
console.log(show.join('\n'));
console.log(xs.slice(0, 5).map((x) => x ** 3).join(), (-Infinity) ** 0.5, 1 / (-0) ** 0.5, 1 / (-0) ** 3, (-2) ** 3, 2 ** 31, 2 ** 53, 10 ** 15, 10 ** 22, 10 ** -5);
const t = []; for (const x of [0, -0, 1, -1, 2.5, -2.5, 1e-60, 1e60, 1e120, Infinity, -Infinity, NaN]) t.push([x ** 2, x ** 3, x ** 4, x ** -1, x ** 0.5, x ** 63].map((v) => Object.is(v, -0) ? '-0' : v).join(' '));
console.log(t.join('\n'));
const m = []; for (const x of [0, -0, 1, -1, 2.5, -2.5, 7, -7, 12, -12, 1e16, -1e17, 1e300, 5e-324, 0.1, 0.3, Infinity, NaN]) for (const y of [1, 3, -3, 0.1, 0.3, 12, 1e-300, 5e-324, 1e15, 1e300, Infinity, 0]) m.push(Object.is(x % y, -0) ? '-0' : x % y);
console.log(m.join());
const i = []; for (let a = -30; a < 30; a++) { i.push(((a % 12) + 12) % 12, Object.is(a % 5, -0), (a % 5) | 0, Object.is(a % -5, -0), a % 7); } console.log(i.join());
const kinds = [1, 1.5, 'x', null, undefined, NaN, Infinity, 2 ** 53, 2 ** 53 - 1, -(2 ** 53), true, {}]; console.log(kinds.map((x) => [Number.isInteger(x), Number.isSafeInteger(x), Number.isFinite(x), Number.isNaN(x)].map(Number).join('')).join(), xs.slice(0, 9).map((x) => [Number.isInteger(x), isNaN(x), isFinite(x), Number.isInteger(Math.floor(x))].map(Number).join('')).join(), [0, 1, -1, 5.7, 2 ** 31, 2 ** 32 + 9].map((x) => Math.clz32(x)).join());
let z = 0; for (let a = 0; a < 4000; a++) { const x = (a * 7919 % 100003) / 97, y = (a * 31 % 977) / 13 - 20; const r = x % y; z = (z * 3 + r + (-x) % y) % 1e7; } console.log(z);
const all = []; for (let i = 0; i < 1500; i++) { const x = random(100000) / 997 + 0.1, k = 3 + (i % 20); all.push(x + ' ' + k + ' ' + Math.pow(x, k)); }
console.log(all.join('\n'));
