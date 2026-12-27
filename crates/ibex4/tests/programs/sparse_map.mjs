// `map` over arrays that were filled out of order, which leaves positions without an element in the result too.
const show = (a) => console.log(a, a.length, Object.keys(a).join(), 0 in a);
const any = (x) => [x][Math.random() < 2 ? 0 : 1];
{ const a = []; let n = 0; "x1y2z3".replace(/\d/g, (d) => { a[++n] = Number(d); return ""; }); show(a.map((x) => x * 2)); show(a.map((x) => x * 2).map((x) => x + 1)); }
{ const a = []; for (const [i, x] of [[4, "e"], [1, "b"]]) a[i] = x; show(a.map((x) => x + x)); show(a.map((x, i) => i)); }
{ const a = []; for (let i = 0; i < 9; i++) if (i % 3 === 1) a[i] = i; show(a.map((x) => x + 0.5)); console.log(a.map((x) => x).filter((x) => x > 1), a.map((x) => [x]).flat()); }
{ const a = []; a[any(3)] = { v: 1 }; show(a.map((x) => x.v)); const b = a.map((x) => x.v); let s = 0; for (const x of b) s += x === undefined ? 1 : 10; console.log(s, b.reduce((p, x) => p + x, 0), b.indexOf(undefined), b.includes(undefined)); }
{ const at = { a: 2, b: 0 }, a = []; for (const k in at) a[at[k]] = k; show(a.map((k) => k.toUpperCase())); }
class Table { rows = []; put(i, x) { this.rows[i] = x; } } { const t = new Table(); t.put(any(2), 5); show(t.rows.map((x) => x + 1)); }
// These have no such positions.
{ const a = []; for (let i = 0; i < 5; i++) a[i] = i * i; show(a.map((x) => x + 1)); }
{ const a = [1]; for (let i = 1; i < 6; i++) a[i] = a[i - 1] * 2; show(a.map((x) => x + 1)); }
{ const a = []; a[0] = 1; a[1] = 1; for (let i = 2; i < 8; i++) a[i] = a[i - 1] + a[i - 2]; show(a.map((x) => -x)); }
{ const a = []; a[0] = 3; for (let i = 0; i < 4; i++) a[i + 1] = a[i] + 1; show(a.map(String)); }
{ const a = []; let n = 0; for (const x of [5, 6, 7, 8]) if (x & 1) a[n++] = x; show(a.map((x) => x / 2)); }
{ const a = []; for (const x of [5, 6, 7]) a[a.length] = x; show(a.map((x) => x + "")); }
{ const a = []; let top = -1; for (const x of [5, 6, 7]) a[++top] = x; show(a.map((x) => x + "!")); }
{ const a = new Array(4); for (let i = 3; i >= 0; i--) a[i] = i; show(a.map((x) => x * x)); }
class Stack { list = []; n = 0; push(x) { this.list[this.n++] = x; } } { const s = new Stack(); for (const x of "abc") s.push(x); show(s.list.map((x) => x + x)); }
