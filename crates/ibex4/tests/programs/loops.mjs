// Loops over typed arrays that can run several turns at a time, and ones that look as if they could.
const odd = [0, -0, 1.5, -2.25, NaN, Infinity, -Infinity, 1e308, 5e-324, 0.1, -7, 3];
function make(n, k) { const a = new Float64Array(n); for (let i = 0; i < n; i++) a[i] = odd[(i * k + 3) % 12] + (i % 5) * 0.5; return a; }
function show(a) { let s = ''; for (let i = 0; i < a.length; i++) s += (Object.is(a[i], -0) ? '-0' : a[i]) + ' '; return s; }

// One loop, any number of turns, with every count left over.
function scale(c, k) { for (let i = 0; i < c.length; i++) c[i] = c[i] * k + 0.25; }
function flip(c) { for (let i = 0; i < c.length; i++) c[i] = -c[i]; }
function set(c, x) { for (let i = 0; i < c.length; i++) c[i] = x; }
function roots(c) { for (let i = 0; i < c.length; i++) c[i] = Math.sqrt(Math.abs(c[i])); }
function round(c) { for (let i = 0; i < c.length; i++) c[i] = Math.floor(c[i]) + Math.ceil(c[i]) * 2 - Math.trunc(c[i]); }
function clamp(c, lo, hi) { for (let i = 0; i < c.length; i++) c[i] = Math.min(Math.max(c[i], lo), hi); }
for (let n = 0; n < 20; n++) {
  const a = make(n, 5);
  scale(a, 3); console.log(n, show(a));
  flip(a); roots(a); console.log(show(a));
  round(a); clamp(a, -0, 1.5); console.log(show(a));
  set(a, n / 3); console.log(show(a));
}

// Each turn needs the one before, or changes what a later one reads.
function forward(c) { for (let i = 1; i < c.length; i++) c[i] = c[i - 1] * 0.5 + 1; }
function backward(c) { for (let i = 0; i + 1 < c.length; i++) c[i] = c[i + 1] * 0.5 + 1; }
function twice(c) { for (let i = 0; i < c.length; i++) { c[i] = c[i] + 1; c[0] = c[i] * 2; } }
function total(c) { let s = 0; for (let i = 0; i < c.length; i++) { c[i] = c[i] + 1; s = s * 0.5 + c[i]; } return s; }
{
  const a = new Float64Array(21);
  for (let i = 0; i < 21; i++) a[i] = i * i;
  forward(a); console.log(show(a)); backward(a); console.log(show(a)); twice(a); console.log(show(a)); console.log(total(a), show(a));
}

// Fixed sizes, from other arrays, with a start and an end of their own.
const N = 23, A = new Float64Array(N * N), B = new Float64Array(N * N), C = new Float64Array(N * N), D = new Float64Array(N * N);
function fill() { for (let i = 0; i < N * N; i++) { const x = odd[(i * 7 + 3) % 12], y = odd[(i * 11 + 1) % 12]; A[i] = Math.abs(x) < 100 ? x + i / 7 : i / 7; B[i] = Math.abs(y) < 100 ? y : 3 - i / 9; } }
fill();
function triad(k) { for (let i = 0; i < N * N; i++) C[i] = A[i] + k * B[i]; }
function part(from) { for (let i = from; i <= 40; i++) D[i] = A[i + 3] * B[i] - A[i]; }
triad(0.1); console.log(show(C));
for (let k = 30; k < 41; k++) part(k);
console.log(show(D));

// Two views of the same memory, one a little further along.
const M = new Float64Array(64), M1 = M.subarray(1, 41), M0 = M.subarray(0, 40);
for (let i = 0; i < 64; i++) M[i] = i;
function shift() { for (let i = 0; i < 40; i++) M1[i] = M0[i] + 0.5; }
shift(); console.log(show(M));

// A loop inside: sums, a product, a smallest, sums of sums, and ends that depend on the turn.
function multiply(x, y, z) { for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) { let s = 0; for (let k = 0; k < N; k++) s += x[i * N + k] * y[k * N + j]; z[i * N + j] = s; } }
function add(x, y, z) { for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) { let s = z[i * N + j], t = 1, m = Infinity; for (let k = 0; k < N; k++) { const q = y[k * N + j]; s += x[i * N + k] * q; t = t * 0.5 + q; m = Math.min(m, q); } z[i * N + j] = s + t - m; } }
function lower(x, y, z) { for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) { let s = 0; for (let k = 0; k <= j; k++) s += x[i * N + k] * y[k * N + j]; z[i * N + j] = s; } }
function across(x, y, z) { for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) { let s = 0; for (let k = 0; k < N; k++) s += x[i * N + k] * y[j * N + k]; z[i * N + j] = s; } }
function same(x, z) { for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) { let s = 0; for (let k = 0; k < N; k++) s += z[k * N + j]; z[i * N + j] = s * 0.01 + x[i * N + j]; } }
multiply(A, B, C); console.log(show(C));
add(A, B, C); console.log(show(C));
lower(A, B, C); console.log(show(C));
across(A, B, C); console.log(show(C));
same(A, C); console.log(show(C));
// Into one of the arrays it reads, which only shows as the program runs.
for (const [x, y, z] of [[A, B, C], [D, B, D], [B, D, D], [D, D, D], [C, D, B]]) {
  for (let i = 0; i < N * N; i++) { D[i] = A[i] / 50; C[i] = i % 9; }
  multiply(x, y, z); console.log(show(z));
}
fill();
// With NaN and infinity in some of the columns.
B[5] = NaN; B[N * 3 + 7] = Infinity; B[N * 4 + 7] = -Infinity; A[N + 2] = -0;
multiply(A, B, C); console.log(show(C));
fill();

// What the loop leaves behind.
function after(c) { let i = 0; for (; i < c.length; i++) c[i] = c[i] / 3; return i; }
function lastOne(c) { let x = 0; for (let i = 0; i < c.length; i++) { x = c[i] / 3; c[i] = x; } return x; }
console.log(after(A), lastOne(B), show(A).length, show(B).length);

// Single precision, integers, and a sum that has to be in order.
const F = new Float32Array(30), I = new Int32Array(30);
for (let i = 0; i < 30; i++) { F[i] = i / 3; I[i] = i * 1e9; }
for (let i = 0; i < 30; i++) { F[i] = F[i] * 1.1; I[i] = I[i] / 3; }
let sum = 0; for (let i = 0; i < 30; i++) sum += F[i] * 1e16 + I[i];
console.log(show(F), I.join(' '), sum);
