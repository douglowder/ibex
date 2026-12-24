// Objects that are tables: copied, counted, written as JSON.
const names = ['alpha', 'beta', 'gamma', 'delta', 'x y', 'é', '€uro', 'constructor', 'toString', '7', '12', '0'];
const make = (n, from = 0) => { const o = {}; for (let i = from; i < from + n; i++) o[names[i % names.length] + (i >= names.length ? i : '')] = i % 5 ? i / 2 : { k: 'v' + i }; return o; };
for (const n of [0, 1, 2, 3, 5, 9, 12, 30, 90]) {
  const o = make(n), c = { ...o }, d = Object.assign({}, o), e = { ...o, extra: 1 };
  c.added = n; d[names[n % 5]] = 'changed';
  console.log(n, Object.keys(o).length, Object.keys(c).length, Object.keys(d).length, Object.keys(e).length, JSON.stringify(o) === JSON.stringify({ ...o }), JSON.stringify(c).length, JSON.stringify(d).length, JSON.stringify(e, null, 1).length);
}
const text = make(5); delete text.beta; const after = { ...text }; after.beta = 1; console.log(JSON.stringify(after), JSON.stringify(text), Object.keys(after).join());
const grow = (o, n) => { const c = { ...o }; for (let i = 0; i < n; i++) c['n' + i] = i; for (let i = 0; i < n; i += 2) delete c['n' + i]; return { ...c }; };
for (const n of [1, 4, 9, 40]) { const g = grow(text, n); console.log(n, JSON.stringify(g), Object.keys(g).length); }
const copy = (o, k, v) => { const c = { ...o }; c[k] = v; return c; };
const plain = { a: 1, b: 'two', c: [3], d: undefined, e: null }; console.log(JSON.stringify(copy(plain, 'z', 1)), JSON.stringify(copy(plain, 'a', 2)), JSON.stringify(copy({}, 'q', 3)));
class P { constructor() { this.m = 1; this.n = 2; } } console.log(JSON.stringify(copy(new P(), 'o', 3)), copy(new P(), 'o', 3));
const own = JSON.parse('{"__proto__": 5, "a": 1}'); console.log(JSON.stringify(copy(own, 'b', 2)), Object.keys(copy(own, 'b', 2)).join());
// Program code that runs while JSON is written
const shy = make(3); shy.t = { toJSON(k) { delete shy.gamma; shy.later = 1; return 'was ' + k; } }; shy.gamma = 'gone?'; console.log(JSON.stringify(shy), Object.keys(shy).join());
const big = make(3); big.t = { toJSON() { for (let i = 0; i < 50; i++) big['more' + i] = i; return 1; } }; big.end = 'end'; console.log(JSON.stringify(big), Object.keys(big).length);
const deep = {}; deep[names[0]] = { [names[1]]: { [names[2]]: [make(2), make(0)] } }; console.log(JSON.stringify(deep), JSON.stringify(deep, null, 2));
deep[names[3]] = deep; try { JSON.stringify(deep); } catch (e) { console.log(e.name, e.message.split('\n')[0]); }
console.log(JSON.stringify(make(5), ['alpha', 'k']), JSON.stringify([make(2), { u: undefined, f: () => 1 }]));
const un = make(0); un[names[0]] = undefined; un[names[1]] = () => 1; un[names[2]] = NaN; console.log(JSON.stringify(un), Object.keys(un).length);
// Counting what arrays and other things list
const holes = [1, , 3]; holes.length = 6; const tagged = [1, 2]; tagged.name = 'n';
console.log(Object.keys([]).length, Object.keys([5, 6, 7]).length, Object.keys(['a', undefined]).length, Object.keys(holes).length, Object.keys(tagged).length, Object.keys(new Uint8Array(4)).length, Object.keys('abc').length, Object.keys(new Map([[1, 2]])).length);
const count = (v) => Object.keys(v).length; console.log([[1.5, 2.5], ['x'], [{}, null], { a: 1 }, 'ab', 5, make(4), new P(), [[]]].map(count).join());
const equal = (a, b) => { if (Object.is(a, b)) return true; if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false; const keys = Object.keys(a); return keys.length === Object.keys(b).length && keys.every((k) => Object.hasOwn(b, k) && equal(a[k], b[k])); };
console.log(equal(make(9), { ...make(9) }), equal(make(9), make(8)), equal([1, [2, 3]], [1, [2, 3]]), equal([1, 2], [1, 3]), equal(plain, { ...plain }), equal(null, {}), equal([, 1], [1, 1]));
