// JSON both ways, copies, and values shown by console.log.
const v = { a: 1, b: [1, 2.5, "x", null, true], c: { d: "e\n" }, u: undefined, f: () => 1, n: NaN, big: 1e21, neg: -0 }; console.log(JSON.stringify(v)); console.log(JSON.stringify(v, null, 2)); console.log(JSON.stringify([undefined, () => 1, []]), JSON.stringify("s"), JSON.stringify(null), JSON.stringify({}), JSON.stringify([]), JSON.stringify(undefined), JSON.stringify({ a: [], b: {} }, null, "\t"), JSON.stringify(v, ["a", "c"]));
const p = JSON.parse('{"a": 1, "b": [1, 2.5, "x\\u0041\\n", null, true, false], "c": {"d": {"e": -1.5e3}}, "x": "y", "": 0, "1": 2}'); console.log(p, p.a + p.b[1], p.c.d.e, p.b[2], p.x, Object.keys(p)); for (const bad of ["{", "[1,]", "{a:1}", "01", "1.", '"abc', "nul", "", "[1] 2"]) { try { JSON.parse(bad); console.log("accepted", bad); } catch (e) { console.log(e.name, e instanceof Error); } }
console.log(JSON.parse("5"), JSON.parse('"s"'), JSON.parse("null"), JSON.parse(" [ 1 , 2 ] "), JSON.parse('"日本\\ud83d\\ude00"'), JSON.parse("1e2"), JSON.parse("-0"), JSON.parse("123456789012")); const rows = JSON.parse(JSON.stringify(Array.from({ length: 50 }, (_, i) => ({ id: i, name: "n" + i, score: i / 4, tags: ["t" + (i % 3)] })))); let t = 0; for (const r of rows) t += r.id + r.score + r.name.length + r.tags.length; console.log(rows.length, t, rows[7]);
class D { constructor() { this.x = 1; } toJSON() { return { d: this.x }; } } console.log(JSON.stringify({ k: new D() }), JSON.stringify({ e: "é😀", q: '"' })); const cyc = { a: 1 }; cyc.self = cyc; try { JSON.stringify(cyc); } catch (e) { console.log(e instanceof TypeError); } const cl = structuredClone({ a: [1, { b: 2 }], m: new Map([[1, "x"]]), s: new Set([5]) }); console.log(cl, cl.m.get(1)); cl.a[1].b = 3; console.log(cl.a[1].b);
console.log([1.5, -0, "it's", 'q"q', [[[[1]]]], { a: { b: { c: { d: 1 } } } }], { "a-b": 1, ok: "s", 3: [] }, [null, undefined], [true]); console.log({ long1: "aaaaaaaaaaaaaaaaaaaa", long2: "bbbbbbbbbbbbbbbbbbbbbbbbb", long3: "cccccccccccccccccccccccc", long4: 1 }); console.log([]); console.log({}); console.log("a", 1, true, null, undefined); console.log(); console.log([["a", 1], ["b", 2]]); console.log(-0, [-0], 0); console.log([{ a: 1, b: 2 }, { a: 3, b: 4 }]); console.log({ f: 1.0, g: [1, 2, 3], s: "x" });
// `toJSON` gets the name, and can change what is being printed.
const seen = [];
class K { constructor(v) { this.v = v; } toJSON(key) { seen.push(typeof key + ":" + key); return this.v; } }
console.log(JSON.stringify({ a: new K(1), b: [new K("x"), 5, new K({ c: new K(null) })], "10": new K([new K(2)]) }));
console.log(JSON.stringify(new K(3)), JSON.stringify([[new K(4)]], null, 2));
console.log(JSON.stringify({ id: new K(1), x: new K(2) }, ["x"]));
console.log(seen.join(" "));
// A `toJSON` that changes what it is part of.
const parent = { list: [], n: 1, s: "s", last: { deep: 1 } };
parent.list.push({ toJSON() { parent.n = "changed"; parent.extra = true; return 1; } });
console.log(JSON.stringify(parent), JSON.stringify(parent));
class P { constructor(x) { this.x = x; } }
const ps = [new P(1), { toJSON() { ps[3].toJSON = function (k) { return "P" + k + this.x; }; return "now"; } }, new P(2), new P(3)];
console.log(JSON.stringify(ps));
console.log(JSON.stringify([new P(4), new P(5)]));
const arr = [1, { toJSON() { arr.length = 3; return 0; } }, 2, 3, 4];
console.log(JSON.stringify(arr));
const grow = [{ toJSON() { grow.push(9); return "g"; } }, 1];
console.log(JSON.stringify(grow), grow.length);
// Cycles.
const c = { name: "c", inner: { back: null } };
c.inner.back = c;
try { JSON.stringify(c); console.log("no error"); } catch (e) { console.log(e instanceof TypeError, e.name); }
const list = [1, [2]];
list[1].push(list);
try { JSON.stringify(list); console.log("no error"); } catch (e) { console.log(e instanceof TypeError, e.name); }
c.inner.back = null;
console.log(JSON.stringify(c), JSON.stringify([c, c, c.inner]));
// Objects that begin like the one before and then differ, in every way.
const texts = [
  '{"a":1,"b":2,"c":3}', '{"a":1,"b":2,"c":3}', '{"a":1,"b":2}', '{"a":1,"b":2,"c":3,"d":4}', '{"a":1,"c":3}', '{"b":2,"a":1}',
  '{ "a" : 1 , "b" : 2 , "c" : 3 }', '{"a":"s","b":2,"c":3}', '{"a":1,"b":null,"c":3}', '{"a":1,"b":2,"c":{"a":1,"b":2,"c":3}}', '{}', '{ }',
  '{"a":1,"b":2.5,"c":3}', '{"a":1,"b":2,"c":-0}', '{"a":1,"a":2,"c":3}', '{"\\u0061":1,"b":2,"c":3}', '{"a":1,"b":2,"c":3,"a":4}',
];
for (const t of texts) console.log(JSON.stringify(JSON.parse(t)), Object.keys(JSON.parse(t)).join(), Object.is(JSON.parse(t).c, -0));
const rows2 = JSON.parse("[" + texts.join() + "," + texts.join() + "]");
console.log(JSON.stringify(rows2), rows2.length);
for (const t of ['{"a":1,"b":2,"c":3', '{"a":1,"b":2,"c":3]', '{"a":1,"b":2,,"c":3}', '{"a":1,"b":2 "c":3}', '{"a":1,"b"2,"c":3}', '{"a":1,"b":2,"c":3}}', '{"a":1,"b":2,}', '{"a":1,"b:2}', '{"a":tru}', '{"a":nulL}', '{"a":01}', '{"a":1.}', '{"a":1e}', '{"a":-}', '{"a":"\n"}', '{"a":"\\x"}', '{"a":"\\u12G4"}'])
  try { console.log("accepted", JSON.parse(t)); } catch (e) { console.log(e instanceof SyntaxError, e instanceof TypeError, e.name); }
// Many names, and many different lists of names.
let wide = "{";
for (let i = 0; i < 100; i++) wide += (i ? "," : "") + '"k' + i + '":' + i;
const w1 = JSON.parse(wide + "}"), w2 = JSON.parse("[" + wide + "}," + wide + ',"more":[1]}]');
console.log(Object.keys(w1).length, w1.k99, w2[1].more, w2[1].k64, JSON.stringify(w1).length, JSON.stringify(w2) === "[" + wide + "}," + wide + ',"more":[1]}]');
let kinds = 0;
for (let i = 0; i < 600; i++) kinds += JSON.stringify(JSON.parse('{"p' + i + '":' + i + ',"q":"' + i + '"}')).length;
for (let i = 599; i >= 0; i--) kinds += JSON.stringify(JSON.parse('{"p' + i + '":' + i + ',"q":' + i + "}")).length;
console.log(kinds);
// Values that are left out, first, in the middle and last; alone; and in arrays.
const f = () => 1;
console.log(JSON.stringify({ a: undefined, b: 1, c: f, d: 2, e: undefined }), JSON.stringify({ a: f }), JSON.stringify([f, undefined, 1]), JSON.stringify({ a: { b: undefined }, c: [undefined] }));
console.log(JSON.stringify({ a: undefined, b: 1, c: f, d: 2, e: undefined }, null, 1), JSON.stringify([{}, [], [[]], { a: [] }], null, "--"), JSON.stringify([1], null, "0123456789abc"));
console.log(JSON.stringify("\u0000\u001f\u007f\u2028\ud800x\udc00\ud83d\ude00\"\\/"), JSON.stringify({ "日本": "é", "\n": "\t", "é": ["ÿ", "Ā"] }), JSON.stringify("x".repeat(47) + "\"" + "y".repeat(48)).length);
console.log(JSON.stringify([NaN, Infinity, -0, 1e21, 1e-7, 0.1, 123456789.125, 5e-324, true, null]), JSON.stringify({ x: new Map([[1, 2]]), y: new Set([1]), z: /a/g, w: new Error("e"), v: new Uint8Array(3) }));
