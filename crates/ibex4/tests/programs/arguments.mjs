// More arguments than there are registers, of both kinds, with callers and callees that also allocate and throw.
function ints(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t) { return [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t].join(); }
function dbl(a, b, c, d, e, f, g, h, i, j, k, l) { return a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 + g * 7 + h * 8 + i * 9 + j * 10 + k * 11 + l * 12; }
function mixed(a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t, u, v, w, x, y, z) { if (z === 0) throw new Error("z " + y); return `${a}${b}${c}${d}${e}${f}${g}${h}${i}${j}${k}${l}${m}${n}${o}${p}${q}${r}${s}${t}${u}${v}${w}${x}${y}${z}`; }
function rec(n, a, b, c, d, e, f, g, h, i, j, k, l, m, o, p, q, r, s) { return n === 0 ? a + b + c + d + e + f + g + h + i + j + k + l + m + o + p + q + r + s : rec(n - 1, b, c, d, e, f, g, h, i, j, k, l, m, o, p, q, r, s, a + 1); }
const o = { v: 1 }; let out = [];
for (let i = 0; i < 3; i++) {
  out.push(ints(i, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19 + i));
  out.push(dbl(i + 0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5, 10.5, 11.5 * i));
  out.push(mixed(i, 0.5, "s", o.v, null, true, i * 0.25, undefined, "t" + i, 1, 2, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5, "u" + i, 10, 11, 12, 13, 14, "y" + i, i + 1));
  out.push(rec(i * 10, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18));
}
console.log(out.join("\n"));
try { mixed(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, "why", 0); } catch (e) { console.log(e.message); }
const f = [ints, (...r) => r.length, (a, b) => b]; for (const g of f) console.log(g(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, o.v));
