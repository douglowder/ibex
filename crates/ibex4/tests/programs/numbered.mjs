// Objects that get properties under numbers: their other properties stay what they are.
const tell = (f) => { try { return f(); } catch (e) { return e.name + ": " + e.message; } };
const any = [1, 2.5, -1, 0, NaN, Infinity, 1e21, 7]; const k = (i) => any[i % any.length] - 0;
const a = { name: "a", size: 3 }; for (let i = 0; i < 8; i++) a[k(i)] = "v" + i; console.log(a, a.name.length, a.size + 1, a.foo, a[2.5], a["2.5"], a.NaN, a.Infinity, a["1e+21"], Object.keys(a), "NaN" in a, "foo" in a);
const e = {}; for (let i = 0; i < 40; i++) e[i * 3 - 0] = i; e.total = "t"; console.log(e.total.length, e[9], e["9"], e[10], e.missing, Object.keys(e).length, JSON.stringify(e).length, Object.values(e).at(-1));
class Box { constructor(n) { this.n = n; this[n - 1] = "under " + (n - 1); } get twice() { return this.n * 2; } } const b = new Box(4); console.log(b, b.n, b.twice, b[3], b[4], b["3"], b.toString === Object.prototype.toString, String(b));
// A setter under a number, and a getter.
const s = { got: [], set 5(v) { this.got.push(v); }, get 6() { return "six"; }, set 7(v) { throw new Error("seven " + v); } }; for (const i of [4, 5, 6]) console.log(tell(() => { s[i - 0] = i; return s[i - 0]; })); console.log(s.got, s, tell(() => { s[3 + 4] = 1; }));
const above = { set 1(v) { this.last = v; } }, below = Object.create(above); for (let i = 0; i < 3; i++) below[i - 0] = i * 10; console.log(below, below.last, Object.keys(below));
// Copies.
const c = { ...a, extra: true }, d = Object.assign({ name: "d" }, e), f = { ...["x", "y"], name: "f" }; console.log(c, d.name, d[6], d.total, Object.keys(d).length, f, f[1], f.name.length); const { name, ...rest } = a; console.log(name, rest, rest.name, rest[7]);
for (const key in a) if (a[key] === undefined) console.log("never"); const list = [10, 20, 30]; for (const i of [0, 5]) list[i - 0] = i; list.note = "n"; console.log(list, list.note.length, list.length);
// Functions, classes, maps and the like can have them too.
const g = function named() { return 1; }; g[k(0)] = "one"; console.log(g[1], g.name, g.length, Object.keys(g)); const m = new Map([[1, 2]]); m[k(7)] = "seven"; console.log(m, m.size, m[7], m.get(1)); class S { static label = "s"; } S[k(3)] = "zero"; console.log(S[0], S.label, S.name, Object.keys(S));
const both = { x: 1 }; for (const key of [1, "x", 2]) both[key] = key; console.log(both, both.x.length); const other = { x: 1, y: "why" }; for (const key of ["x", 3, "z"]) other[key] = other.y.length; console.log(other, other.y, other.z);
delete a[1]; delete a[k(1)]; console.log(a, 1 in a, a.hasOwnProperty(2.5), Object.hasOwn(a, "name")); Object.defineProperty(a, k(0), { value: "back", enumerable: false }); console.log(a[1], Object.keys(a), a.name);
const frozen = Object.freeze({ p: 1, 2: "two" }); console.log(tell(() => { frozen[k(0)] = 1; }), tell(() => { frozen[2 + 0] = 1; }), frozen);
// Nodes of a tree whose lists are edited by position.
const edit = (node, edits) => { const list = Array.isArray(node); node = list ? node.slice() : { ...node }; let off = 0; for (let i = 0; i < edits.length; i += 2) { const at = edits[i], v = edits[i + 1]; if (list) { const j = at - off; if (v === null) { node.splice(j, 1); off++; } else node[j] = v; } else node[at] = v; } return node; };
console.log(edit([1, 2, 3], [0, null, 2, 9]), edit({ kind: "K", name: { kind: "N", value: "v" } }, ["name", "text"]), edit({ kind: "K", list: [1] }, ["list", [2, 3]]).list.length);
