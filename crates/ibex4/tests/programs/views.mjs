// A view shares its memory with the array it was made from.
function through(a, v) {
  const x = a[4];
  v[0] = x + 100;
  const y = a[4];
  return [x, y];
}
const a = new Float64Array(16);
for (let i = 0; i < 16; i++) a[i] = i;
const v = a.subarray(4, 12);
console.log(through(a, v).join(' '));
function sum(a, v, n) {
  let s = 0;
  for (let i = 0; i < n; i++) { v[i] = v[i] * 2; s += a[4]; }
  return s;
}
console.log(sum(a, v, 4));
const w = v.subarray(1, 3);
w[0] = -1;
console.log(a[5], v[1], w[0], w.length);
const c = a.slice(4, 8);
c[0] = 77;
console.log(a[4], c[0]);
// The same shift that vectorizing would get wrong: each element is made from the one before it.
function run(d, s, n) { for (let i = 0; i < n; i++) d[i] = s[i] + 1; }
const m = new Float64Array(12);
run(m.subarray(1), m, 11);
console.log(m.join(' '));
const bytes = new Uint8Array(8), part = bytes.subarray(2, 6);
part.fill(9);
bytes[3] = 300;
console.log(bytes.join(' '), part.join(' '));
