// Rotations, and operands whose bits are turned over: one instruction each when compiled.
const some = [0, 1, -1, 2, 0x80000000 | 0, 0x7fffffff, 0x12345678, -0x12345678, 0xdeadbeef | 0];
const out = [];
for (const x of some) {
  out.push((x << 7) | (x >>> 25), (x >>> 7) | (x << 25), (x << 31) ^ (x >>> 1), ((x << 16) + (x >>> 16)) | 0, (x << 1) | (x >>> 31));
  // Not rotations: the sign comes along, bits are missing, or some are there twice.
  out.push((x << 7) | (x >> 25), (x << 7) | (x >>> 24), (x << 9) | (x >>> 25), (x << 9) + (x >>> 25), (x << 9) ^ (x >>> 25), (x >>> 7) | (x >>> 25));
}
console.log(out.join());
const left = (x, n) => (x << n) | (x >>> (32 - n)), right = (x, n) => (x >>> n) | (x << (32 - n)), neg = (x, n) => (x << n) | (x >>> -n), sum = (x, n) => ((x << n) + (x >>> (32 - n))) | 0, xor = (x, n) => (x << n) ^ (x >>> (32 - n)), other = (x, n) => (x << n) | (x >>> (31 - n));
for (const f of [left, right, neg, sum, xor, other]) {
  const list = [];
  for (const x of some) for (let n = -1; n <= 33; n += n < 2 || n > 30 ? 1 : 7) list.push(f(x, n));
  console.log(f.name, list.join());
}
const mixed = [];
for (const x of some) for (const y of some) mixed.push(x & ~y, ~x & y, x | ~y, ~x | y, x ^ ~y, ~x & ~y, ~x | ~y, ~(x & y), (x & y) ^ (~x & 5), x & ~7, x | ~7, ~x & 0xff);
console.log(mixed.reduce((a, b) => (Math.imul(a, 31) + b) | 0, 7), mixed.slice(100, 130).join());
const same = (x) => [x & ~x, x | ~x, x ^ ~x, ~x & 0, ~x | 0, (x >>> 0) & ~x];
console.log(some.map(same).join(' '));
const flags = (a, b) => [a > 1 && !(b > 1), (a & ~b) !== 0, (a & ~b) > 0, !!(a & ~1)];
console.log(flags(3, 1).join(), flags(0, 5).join(), flags(-1, 0).join());

// SHA-256, checked against the published digest of "abc".
const primes = [];
for (let n = 2; primes.length < 64; n++) if (primes.every((p) => n % p !== 0)) primes.push(n);
const part = (x) => ((x - Math.floor(x)) * 4294967296) | 0, K = primes.map((p) => part(Math.cbrt(p)));
function sha256(bytes) {
  const h = primes.slice(0, 8).map((p) => part(Math.sqrt(p))), all = [...bytes, 0x80], w = new Array(64).fill(0);
  while (all.length % 64 !== 56) all.push(0);
  for (let i = 7; i >= 0; i--) all.push(i > 3 ? 0 : ((bytes.length * 8) >>> (i * 8)) & 255);
  for (let at = 0; at < all.length; at += 64) {
    for (let i = 0; i < 16; i++) w[i] = (all[at + i * 4] << 24) | (all[at + i * 4 + 1] << 16) | (all[at + i * 4 + 2] << 8) | all[at + i * 4 + 3];
    for (let i = 16; i < 64; i++) {
      const a = w[i - 15], b = w[i - 2];
      w[i] = (w[i - 16] + (right(a, 7) ^ right(a, 18) ^ (a >>> 3)) + w[i - 7] + (right(b, 17) ^ right(b, 19) ^ (b >>> 10))) | 0;
    }
    let [a, b, c, d, e, f, g, k] = h;
    for (let i = 0; i < 64; i++) {
      const t = (k + (right(e, 6) ^ right(e, 11) ^ right(e, 25)) + ((e & f) ^ (~e & g)) + K[i] + w[i]) | 0, u = ((right(a, 2) ^ right(a, 13) ^ right(a, 22)) + ((a & b) ^ (a & c) ^ (b & c))) | 0;
      [k, g, f, e, d, c, b, a] = [g, f, e, (d + t) | 0, c, b, a, (t + u) | 0];
    }
    [a, b, c, d, e, f, g, k].forEach((x, i) => { h[i] = (h[i] + x) | 0; });
  }
  return h.map((x) => (x >>> 0).toString(16).padStart(8, '0')).join('');
}
const digest = sha256([...'abc'].map((c) => c.charCodeAt(0)));
console.log(digest, digest === 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
