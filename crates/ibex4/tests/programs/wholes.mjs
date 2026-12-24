// Whole numbers that don't fit in 32 bits, going around loops.
const show = (...a) => console.log(...a);
const rotl = (x, n) => (x << n) | (x >>> (32 - n));
function sha1ish(state, words) {
  const h = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
  let [a, b, c, d, e] = state ?? h;
  for (let i = 0; i < words.length; i++) { const t = (rotl(a, 5) + ((b & c) | (~b & d)) + e + 0x5a827999 + words[i]) | 0; e = d; d = c; c = rotl(b, 30); b = a; a = t; }
  [a, b, c, d, e].forEach((x, i) => { h[i] = (h[i] + x) >>> 0; });
  return h;
}
const w = Array.from({ length: 40 }, (_, i) => (i * 2654435761) >>> 0), v = w.map((x) => x | 0);
show(sha1ish(null, w), sha1ish(null, v), sha1ish(null, w.slice(0, 1)), sha1ish(null, []));
show(sha1ish([1, 2, 3, 4, 5], w), sha1ish([1.5, 2, 3, 4, 5], w), sha1ish([NaN, -0, 3, 4, undefined], w), sha1ish([2 ** 53, 2 ** 60, -(2 ** 40), 1e300, Infinity], w.slice(0, 3)));
const fnv = (s, h = 0x811c9dc5) => { for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 0x01000193); return h >>> 0; };
show(fnv(''), fnv('a'), fnv('hello world'), fnv('hello', 7), fnv('hello', 4294967295.5), fnv('x', NaN), fnv('', 2 ** 40 + 3), fnv('q', 2 ** 40 + 3));
const mixing = (from, n) => { let x = from, y = 0; for (let i = 0; i < n; i++) { y = (x + 4294967295 + y) | 0; x = (y >>> 0) + 2147483648; } return [x, y]; };
show(mixing(0, 0), mixing(0, 1), mixing(4294967296, 5), mixing(-1, 9), mixing(0.5, 3), mixing(9007199254740991, 2), mixing(-0, 0), Object.is(mixing(-0, 0)[0], -0));
const chacha = (key, rounds) => {
  const s = [0x61707865, 0x3320646e, 0x79622d32, 0x6b206574, ...key];
  let [x0, x1, x2, x3, x4, x5, x6, x7] = s;
  for (let i = 0; i < rounds; i++) { x0 = (x0 + x4) | 0; x3 = rotl(x3 ^ x0, 16); x2 = (x2 + x3) | 0; x4 = rotl(x4 ^ x2, 12); x1 = (x1 + x5) >>> 0; x7 = rotl(x7 ^ x1, 8); x6 = (x6 + x7) >>> 0; x5 = rotl(x5 ^ x6, 7) >>> 0; }
  return [x0, x1, x2, x3, x4, x5, x6, x7].map((x, i) => (x + s[i]) >>> 0);
};
show(chacha([1, 2, 3, 4], 20), chacha([4294967295, 2147483648, 0, 7], 1), chacha([1, 2, 3, 4], 0), chacha([1, 2], 3), chacha([1.25, -2.75, 1e10, -1e10], 4));
const total = (a) => { let t = 0; for (const x of a) t += x; return t; };
show(total([4294967295, 4294967295, 1]), total([2 ** 52, 2 ** 52, 1, 1, 1]), total([-0]), Object.is(total([-0]), 0), total([0.1, 0.2]), total([]), total([4294967295, undefined]));
const adler = (s) => { let a = 1, b = 0; for (let i = 0; i < s.length; i++) { a = (a + s.charCodeAt(i)) % 65521; b = (b + a) % 65521; } return ((b << 16) | a) >>> 0; };
show(adler('Wikipedia'), adler('x'.repeat(5000)));
const each = [5, 6, 7]; const seen = []; each.forEach((x, i) => { seen.push(i); each[i] = x * 1e9; if (i === 0) each.push(9); }); show(seen, each);
const grid = [1, 2, 3, 4]; grid.forEach((x, i) => { grid[i] = grid[(i + 1) % 4] ?? 'none'; }); show(grid, [1, 2].map((x, i) => [10, 20, 30][i + 1]), [1, 2, 3].map((x, i, a) => a[i + 1]));
const wide = (seed) => { let lo = seed >>> 0, hi = 0xdeadbeef; for (let i = 0; i < 50; i++) { const t = lo + hi + i; lo = (t ^ (hi >>> 3)) >>> 0; hi = (hi + t) >>> 0; if (lo % 7 === 0) hi = 0xffffffff; } return lo * 4294967296 + hi; };
show(wide(1), wide(2 ** 32 - 1), wide(-5));
