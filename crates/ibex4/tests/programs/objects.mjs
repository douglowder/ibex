// Objects: homes shared by values of different types, properties added, moved, deleted and computed.
const a = { x: 1, y: 2.5, z: "s", n: null, t: true, f: undefined };
console.log(a, a.x + a.y, a.z, a.missing, "x" in a, "q" in a, Object.keys(a), Object.values(a).length, Object.entries({ p: 1, q: 2 }));
const b = { x: "text", y: { x: 3 } }; console.log(b.x, b.y.x, b);
function readX(o) { return o.x; } console.log(readX(a), readX(b), readX(b.y), readX({}), readX({ x: [1] }));
const c = {}; c.x = 1; c.w = 2; c.x = "now a string"; c.x = 5.5; c["dyn" + 1] = 7; c[3] = "three"; c[1] = "one"; console.log(c, Object.keys(c), c.dyn1, c[3], c["3"]);
delete c.w; console.log(c, c.w, "w" in c, delete c.nothing); c.w = "again"; console.log(Object.keys(c));
const d = { ...a, x: 10, ...{ y: "over" }, extra: [1, 2] }; console.log(d); const { x, z: renamed, ...rest } = d; console.log(x, renamed, rest);
const big = {}; for (let i = 0; i < 100; i++) big["k" + i] = i * i; let total = 0; for (const k in big) total += big[k]; console.log(total, Object.keys(big).length, big.k50, big.k100);
for (let i = 0; i < 90; i++) delete big["k" + i]; console.log(big);
const m = { inc(n) { return n + this.base; }, base: 10, ["comp" + "uted"]: 1, "quoted key": 2, 5: "five" }; console.log(m.inc(5), m.computed, m["quoted key"], m[5], Object.keys(m));
const counter = { n: 0 }; for (let i = 0; i < 10; i++) counter.n += i; counter.n++; counter.n -= 0.5; console.log(counter.n);
const nested = { l: { l: { v: 1 }, v: 2 }, v: 3 }; nested.l.l.v = "deep"; console.log(nested, nested.l.l.v, nested?.l?.q?.v, nested.q?.v.w.z);
function make(i) { return i % 2 ? { kind: "odd", i } : { kind: "even", i, half: i / 2 }; } let acc = 0; for (let i = 0; i < 10; i++) { const o = make(i); acc += o.kind === "odd" ? o.i : o.half; } console.log(acc);
const fz = Object.freeze({ a: 1 }); let threw = false; try { fz.a = 2; } catch (e) { threw = e instanceof TypeError; } console.log(fz.a, threw);
const as = Object.assign({ a: 1 }, { b: 2 }, null, { a: 3 }); console.log(as, Object.fromEntries([["u", 1], ["v", 2]]));
const e1 = {}; Object.defineProperty(e1, "hidden", { value: 5, enumerable: false }); e1.shown = 1; console.log(Object.keys(e1), e1.hidden, JSON.stringify(e1));
let log = ""; for (const k in { b: 1, a: 2, 2: 3, 1: 4 }) log += k; console.log(log);
const same = a; console.log(same === a, a === { x: 1 }, a == a, [a].indexOf(a), { a: 1 }.a);
const shapes = []; for (let i = 0; i < 6; i++) { const o = { id: i }; if (i & 1) o.tag = "t" + i; if (i & 2) o.val = i * 1.5; shapes.push(o); } console.log(shapes, shapes.map((o) => o.tag ?? o.val ?? "none"));
const nums = { v: 1 }; nums.v = 1.5; nums.v = -0; console.log(Object.is(nums.v, -0), 1 / nums.v); nums.v = NaN; console.log(nums.v);
const mixed = [{ q: 1 }, { q: 2.5 }, { q: "s" }, { q: null }, { q: undefined }, { q: [1] }, { q: { q: 1 } }, {}]; console.log(mixed.map((o) => typeof o.q).join(), mixed);
console.log({}.toString(), String({}), {} + "", `${[1, [2, 3]]}`, String(null), String([null]), [] + []);
console.log(a.hasOwnProperty("x"), a.hasOwnProperty("toString"), c.hasOwnProperty("w"));

// One of several new objects, which don't all have the same properties.
function pick(n) {
  let s = 0;
  let text = '';
  for (let i = 0; i < n; i++) {
    const p = i % 3 === 0 ? { x: i, y: 1 } : i % 3 === 1 ? { x: 2 * i } : { y: 5, x: 0.5 };
    s += p.x + (p.y ?? 100);
    const q = i & 1 ? { name: 'odd', n: i } : { name: 'even', n: null };
    text += q.name[0] + (q.n ?? '-');
    const r = i & 2 ? { v: i } : { v: 'v' + i };
    text += r.v;
  }
  return s + text;
}
console.log(pick(9));

// Printing at the depth where only empty things are shown in full.
class Bare { } class Full { constructor() { this.x = 1; } }
const deep = (x) => [[[x, [x], { x }]]];
for (const x of [{}, [], new Map(), new Set(), new Bare(), new Full(), { a: 1 }, [1], new Map([[1, 2]]), new Set([1]), () => 1, function f() { }, class Q { }, /x/g, new Uint8Array(0), new Uint8Array(2), 'str', 5, null, undefined, true, [,], Object.assign([], { k: 1 }), Object.assign(() => 1, { k: 1 }), Object.assign(new Map(), { k: 1 }), Promise.resolve(1), new Map([[{}, []]]), [[]], [{}]]) { console.log(deep(x)); console.log([deep(x)]); }
console.log({ a: { b: { c: {} } } }, { a: { b: { c: { d: 1 } } } }, { a: { b: { c: [] } } }, { a: { b: { c: [1] } } });
