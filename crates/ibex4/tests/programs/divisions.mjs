// Division and remainder by constants for numbers of all sizes and signs, against division by a variable.
const ms = [2, 3, 5, 6, 7, 8, 10, 12, 100, 255, 641, 1000, 4096, 65535, 139968, 1000003, 16777216, 2147483647];
const xs = [];
for (const m of ms) for (const k of [0, 1, 2, 3, 1000, 99999]) for (const d of [-1, 0, 1]) { const x = m * k + d; if (x < 2 ** 53) xs.push(x, -x); }
xs.push(2147483647, -2147483648, 2147483646, -2147483647, 4294967295, 4294967296, 2 ** 53 - 1, -(2 ** 53 - 1), 2 ** 52, 1e15);
let h = 0, n = 0;
const add = (v) => { n++; h = (Math.imul(h, 31) + (Object.is(v, -0) ? 7 : v % 1000003)) | 0; };
function ints(x) {
  x = x | 0;
  add((x / 2) | 0); add((x / 3) | 0); add((x / 7) | 0); add((x / 8) | 0); add((x / 10) | 0); add((x / 641) | 0); add((x / 139968) | 0); add((x / 2147483647) | 0);
  add((x % 2) | 0); add((x % 3) | 0); add((x % 6) | 0); add((x % 8) | 0); add((x % 100) | 0); add((x % 65535) | 0); add((x % 1000003) | 0); add((x % 2147483647) | 0);
  add(x % 2); add(x % 5); add(x % 1000);
  add(x % 3 === 0 ? 1 : 2); add(x % 2 !== 0 ? 1 : 2); add(x % 6 === 0 ? 1 : 2); add(x % 7 == 0 ? 1 : 2); add(x % 8 === 0 ? 3 : 4); add(x % 255 === 0 ? 3 : 4); add(x % 2147483647 === 0 ? 5 : 6);
}
function counts(x) {
  x = x >>> 0;
  add(x % 3); add(x % 10); add(x % 12 === 0 ? 1 : 2); add(x % 5 === 0 ? 1 : 2); add(x % 4096); add(Math.floor(x / 3)); add(Math.floor(x / 10)); add((x / 1000) >>> 0); add(x % 139968); add(x % 1000003 === 0 ? 1 : 0);
  const y = x & 0xFFFF;
  add(y % 3); add(y % 10); add((y / 10) | 0); add((y / 255) | 0); add(y % 641); add(y % 6 === 0 ? 1 : 2); add(y % 65535 === 0 ? 1 : 2); add(y % 7 !== 0 ? 1 : 2);
}
function big(x) {
  add(x % 3); add(x % 10); add(x % 1000003); add(x % 2147483647); add(x % 8); add(Math.floor(x / 7)); add(Math.trunc(x / 10));
}
for (const x of xs) { ints(x); counts(x); big(x); }
let seed = 1, s2 = 7;
for (let i = 0; i < 3000; i++) { seed = (seed * 16807) % 2147483647; s2 = (s2 * 1103515 + 12345) % 1000003; add(seed); add(s2); add(seed % 97); ints(seed * 2); counts(seed); }
// The same by numbers that aren't constants.
let g = 0;
for (const m of ms) for (const x of xs) { const y = x | 0; g = (g * 31 + ((y / m) | 0) + ((y % m) | 0) + (y % m === 0 ? 1 : 0)) | 0; }
console.log(n, h, g);
