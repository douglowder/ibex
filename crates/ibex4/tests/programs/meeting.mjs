// Variables of loops that closures use: every turn has its own, which starts as a copy and is read before it changes.
function walk(n) { let s = 0; for (let i = 0; i < 4; s = (s + walk(n - 1)) % 1009, s = (s * 10 + i) % 1009, i++) { const get = () => i; s += get() * n; if (n <= 0) return i + 1; } return s; }
function twice(n) { let s = 0; for (let i = 1; i < 40; s = (s + twice(n - 1)) % 997, s = (s * 3 + i) % 997, i *= 2, s = (s + twice(n - 2) + i) % 997, i += 1) { const add = (x) => { s += x * i; }; add(n); if (n <= 0) break; } return s; }
function both(n, k) { let s = ''; for (let i = 0, j = n; i < j; s += both(n - 2, k + 1).length + i, i++, s += j, j -= k & 1) { const show = () => i + ':' + j + ' '; if ((i + k) % 3) s += show(); } return s; }
console.log([0, 1, 2, 3, 4].map(walk).join(), [0, 1, 2, 3, 4].map(twice).join(), both(6, 0), both(7, 1));
// Objects made on two ways that meet.
class P { constructor(x, f) { this.a = x; this.b = f(x - 1); this.a = this.a * 2 + this.b; } }
const deep = (n) => (n > 0 ? new P(n, deep).a + n : 1), pick = (k, x) => { let p; if (k) p = new P(x, deep); else p = new P(x + 1, (y) => y); return p.a * 100 + p.b; };
console.log([0, 1, 2, 3, 4, 5].map((i) => pick(i & 1, i)).join());
