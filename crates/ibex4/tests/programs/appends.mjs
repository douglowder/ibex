// Arrays that grow by index, right behind the last element or further on, and arrays that are filled.
const show = (...a) => console.log(...a);
const table = (n, m) => { const d = []; for (let i = 0; i <= n; i++) { d[i] = [i]; for (let j = 1; j <= m; j++) d[i][j] = i === 0 ? j : d[i - 1][j] + d[i][j - 1]; } return d; };
show(table(4, 5).map((r) => r.join()).join(' | '), table(12, 40)[12].length, table(12, 40)[12][40]);
const kinds = { ints: (i) => i, doubles: (i) => i / 4, texts: (i) => 't' + i, objects: (i) => ({ i }), mixed: (i) => (i % 3 === 0 ? i : i % 3 === 1 ? 'x' + i : [i]), flags: (i) => i % 2 === 0 };
for (const [name, f] of Object.entries(kinds)) {
  const a = [], b = [], c = [];
  for (let i = 0; i < 200; i++) { a[i] = f(i); b[b.length] = f(i); c.push(f(i)); if (i % 37 === 5) b.pop(), b.push(f(i)); }
  show(name, a.length, JSON.stringify(a) === JSON.stringify(b), JSON.stringify(a) === JSON.stringify(c), JSON.stringify(a.slice(60, 66)));
}
// Two that grow at the same time, so that neither can stay where it is.
const p = [], q = []; for (let i = 0; i < 500; i++) { p[i] = i; q[i] = i * 2; if (i % 50 === 0) p[i] = [i].concat([i]).length; }
show(p.length, q.length, p.reduce((a, b) => a + b, 0), q.reduce((a, b) => a + b, 0));
// Positions that aren't the next one.
const at = (a, i, x) => { a[i] = x; return a; };
show(at([1, 2], 2, 3), at([1, 2], 4, 3), at([1, 2], 1, 3), at([], 0, 1), at([], 3, 1).length, at([1], 1.5, 2)[1.5], at([1], -1, 2)[-1], at([1], NaN, 2).length, at([1, 2], 4294967295, 5).length);
const half = [0, 1]; for (const i of [2, 2.5, 3, '4', 5]) half[i] = i; show(half.length, half[2.5], half[4], half.join());
const count = (s) => { const n = []; for (const c of s) { const i = c.charCodeAt(0) - 97; n[i] = (n[i] ?? 0) + 1; } return n; };
show(count('abcab').join(), count('ca').length, 0 in count('c'), count('c').indexOf(undefined));
// A frozen array doesn't grow, and one that shrinks can grow again.
const again = [1, 2, 3, 4, 5]; again.length = 2; again[2] = 'three'; again[again.length] = 4; show(again);
const pops = []; for (let i = 0; i < 100; i++) { pops[pops.length] = i; if (i % 3 === 2) pops.pop(); } show(pops.length, pops[66], pops.at(-1));
let n = 0; const out = []; const emit = (x) => { out[n++] = x; }; for (let i = 0; i < 1000; i++) emit(i ^ 5); show(out.length, n, out[999], out.lastIndexOf(4));
// Large ones, beyond what fits in one block.
const big = []; for (let i = 0; i < 100000; i++) big[i] = i * 1.5; show(big.length, big[99999], big[31]);
const words = []; for (let i = 0; i < 20000; i++) { words[i] = 'w' + (i % 7); } show(words.length, new Set(words).size, words[19999]);
// Filling, whole or in part.
show([1, 2, 3, 4].fill(0), [1, 2, 3, 4].fill(9, 1), [1, 2, 3, 4].fill(9, 1, 3), [1, 2, 3].fill(7, -2, -1), [1, 2, 3].fill(5, 3, 1), [1, 2].fill('x'), [].fill(1), [1, 2, 3].fill({ a: 1 }).every((x, _, l) => x === l[0]));
show(new Int8Array(19).fill(-1.5).join(), new Int8Array(5).fill(300, 1, 4).join(), new Int8Array(3).fill(NaN)[0], new Int8Array(0).fill(1).length);
show(new Uint8Array(19).fill(-1.5).join(), new Uint8Array(5).fill(300, 1, 4).join(), new Uint8Array(3).fill(NaN)[0], new Uint8Array(0).fill(1).length);
show(new Uint8ClampedArray(19).fill(-1.5).join(), new Uint8ClampedArray(5).fill(300, 1, 4).join(), new Uint8ClampedArray(3).fill(2.5)[0]);
show(new Int16Array(19).fill(-1.5).join(), new Int16Array(5).fill(70000, 1, 4).join(), new Uint16Array(9).fill(-1).join(), new Uint16Array(5).fill(300, 1, 4).join());
show(new Int32Array(19).fill(-1.5).join(), new Int32Array(5).fill(3e9, 1, 4).join(), new Uint32Array(5).fill(-1).join(), new Uint32Array(5).fill(300, 1, 4).join());
show(new Float32Array(5).fill(-1.5).join(), new Float32Array(5).fill(0.1, 1, 4).join(), new Float64Array(3).fill(NaN).join(), new Float64Array(7).fill(0.1, 1, 4).join());
// Numbers that aren't positions name properties.
const odd = [1, 2]; for (const k of [-1, 1.5, NaN, 1e21, -Infinity]) odd[k] = 'at ' + k;
show(odd, Object.keys(odd).join(), odd[-1], odd[1.5], odd[0 / 0], odd[1e21], odd[-1 / 0], odd[-2], odd[0.5], odd.length, JSON.stringify(odd), -1 in odd, delete odd[-1], odd[-1]);
for (const k in odd) show(k, odd[k]);
const look = (l, i) => l[i]; show(look(odd, 1.5), look(odd, 1), look(odd, 5), look([5, 6], 1.5), look([5, 6], -1), look('ab', -1), look('ab', 0.5), look('ab', 1));
const names = { NaN: 1, '-1': 2, Infinity: 3, '1e+21': 4, 0.5: 5, 7: 6 }; const none = { a: 1, b: 2 };
show([0 / 0, -1, 1 / 0, 1e21, 0.5, 7, 8, -0].map((k) => names[k]).join('|'), [0, 1.5, -1, NaN].map((k) => none[k]).join('|'));
const fields = new (class { constructor() { this.n = 0; this.list = []; } add(x) { this.list[this.n++] = x; return this; } at(i) { return this.list[i]; } })(); fields.add('a').add('b').add('c'); show(fields.at(0), fields.at(2), fields.at(3), fields.at(-1), fields.list);
const memo = []; const fib = (n) => { if (n < 2) return n; if (memo[n] !== undefined) return memo[n]; return (memo[n] = fib(n - 1) + fib(n - 2)); }; show(fib(60), memo.length, memo[0], memo[1], memo[2]);
const failed = (f) => { try { return f(); } catch (e) { return `${e.name}: ${e.message}`; } };
show(failed(() => new Array(-1).length), failed(() => new Array(1.5).length), failed(() => { const l = [1]; l.length = -1; return l.length; }), failed(() => new Array(5).fill(0).length), failed(() => new Uint8Array(-1).length), failed(() => new Array(-5).fill(0).length));
