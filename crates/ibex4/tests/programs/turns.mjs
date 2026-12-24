// Short loops, for every number of turns around the four that run with one test.
const N = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 17], V = new Int32Array(24), B = new Uint8Array(24), D = new Float64Array(24);
for (let i = 0; i < 24; i++) { V[i] = Math.imul(i + 3, 0x9e3779b1); B[i] = i * 37; D[i] = (i - 7) * 1.25; }

function xor(n) { let h = 0; for (let i = 0; i < n; i++) h ^= V[i]; return h; }
function mix(n) { let h = 0x811c9dc5 | 0; for (let i = 0; i < n; i++) h = Math.imul(h ^ B[i], 16777619); return h >>> 0; }
function steps(n, by) { let s = 0, i = 0; for (; i < n; i += 3) s = (s + B[i]) | 0; let k = 1; for (; k < n; k += 7) s = (s ^ k) | 0; for (let j = 0; j < n; j += by) s = (s + j) | 0; return [s, i, k]; }
function last(n) { let a = -1, b = -2, i = 0; for (; i < n; i++) { b = a; a = B[i]; } return [a, b, i]; }
function both(n) { let lo = 1 << 30, hi = -(1 << 30); for (let i = 0; i < n; i++) { const x = V[i]; if (x < lo) lo = x; if (x > hi) hi = x; } return [lo, hi]; }
function bits(n) { let c = 0; for (let i = 0; i < n; i++) { if (B[i] & 1) c++; if ((B[i] & 6) === 4) c += 100; } return c; }
function sums(n) { let s = 0, t = 0, m = 0; for (let i = 0; i < n; i++) { s += V[i]; t += D[i]; m += i % 3 === 0 ? 1 : 0; } return [s, t, m]; }
function fill(n, by) { const a = new Int32Array(24); for (let i = 0; i < n; i++) a[i] = i * by; for (let i = 1; i < n; i++) a[i] = (a[i] + a[i - 1]) | 0; return a.slice(0, n + 1).join(' '); }
function shift(n) { const a = [...B.slice(0, 20)]; for (let i = 0; i < n; i++) a[i] = a[i + 1]; for (let i = n; i > 0; i--) a[i] = a[i - 1]; return a.join(' '); }
for (const n of N) console.log(n, xor(n), mix(n), steps(n, 2), last(n), both(n), bits(n), sums(n));
for (const n of N) console.log(fill(n, 3), '|', shift(n));

// Counters close to where 32 bits end.
function top(from, to) { let n = 0, x = 0; for (let i = from; i < to; i++) { n++; x ^= i; } return [n, x]; }
function skip(from, to) { let n = 0, x = 0; for (let i = from; i < to; i += 64) { n++; x = (x + i) | 0; } return [n, x]; }
for (const k of [0, 1, 3, 4, 5, 9]) console.log(top(2147483647 - k, 2147483647), top(-2147483648, -2147483648 + k), skip(2147483647 - 64 * k, 2147483647), skip(2147483000, 2147483647 - k));
console.log(top(5, 5), top(6, 5), top(-3, 3), skip(-100, 100));

// Characters that are compared with several others, in both widths of text.
function kind(c) { if (c === 32 || c === 10 || c === 9) return 'space'; if (c === 34) return 'quote'; if (c === 92) return 'slash'; if (c >= 48 && c <= 57) return 'digit'; if (c === 0x3000) return 'wide space'; return 'other'; }
function count(s) { let a = 0, b = 0, c = 0; for (let i = 0; i < s.length; i++) { const x = s.charCodeAt(i); if (x === 32 || x === 10 || x === 13 || x === 9) a++; else if (x === 34 || x === 39) b++; else if (x < 32) c++; } return [a, b, c]; }
function first(s) { for (let i = 0; i < s.length; i++) switch (s[i]) { case ' ': case '\t': break; case '#': return 'comment'; case '"': case "'": return 'text'; default: return 'word ' + i; } return 'nothing'; }
for (const s of ['', ' \t#', '  "x"', 'a "b"\n\'c\' \x01\x02', '日 本\t"語"\u3000\x03', '\u3000#', '   ', "é'é' \r\n"]) console.log(count(s), first(s), [...s].map((c) => kind(c.charCodeAt(0))).join());

// Variables that are sometimes whole, sometimes not, sometimes nothing.
function either(n) { let x = 0, y; const out = []; for (let i = 0; i < n; i++) { if (i % 3 === 0) x += 1; else if (i % 5 === 4) x += 0.5; if (i === 6) y = x; if (i === 9) y = undefined; if (i === 11) y = 'text'; out.push(x | 0, y); } return out.join(); }
function loose(n) { let x; for (let i = 0; i < n; i++) x = x === undefined ? i : x + 1; return x; }
function hold(n) { let m = null; for (let i = 0; i < n; i++) { if (m === null || B[i] > m) m = B[i]; } return m; }
function objects(n) { let o = null, d = 0; for (let i = 0; i < n; i++) { o = { v: i, next: i % 4 === 3 ? null : o }; } for (let p = o; p !== null; p = p.next) d += p.v; return d; }
console.log(either(14), loose(0), loose(1), loose(5), hold(0), hold(9), objects(0), objects(11));
