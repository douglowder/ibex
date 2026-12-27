// Names that are numbers written out.
const hide = [(x) => x][Math.floor(Math.random())];
const out = [];
const say = (...a) => out.push(a.map((x) => typeof x === "string" ? JSON.stringify(x) : String(x)).join(" "));
// an object written only under numbers, gone through by name
const places = {};
for (let i = 0; i < 5; i++) places[i * 3] = i;
places[-1] = 7;
places[1.5] = 8;
places[1e21] = 9;
places[NaN] = 10;
places[Infinity] = 11;
let sum = 0;
for (const id in places) {
  const n = places[id];
  sum += n;
  if (n > 2) places[id] = n - 1;
  say(id, typeof id, n, places[id], id.length, id + 1, id < 5);
}
say(sum, Object.keys(places).join());
delete places[hide("3")];
for (const [k, v] of Object.entries(places)) say(k, v, k === "0", places[k] === v);
// lists, their texts, and typed arrays
const list = hide([5, 6, 7]);
for (const i in list) { list[i] = list[i] * 2; say(i, list[i], list[i + 1], list[+i + 1]); }
list.extra = "x";
for (const i in list) say(i, list[i]);
const copy = [];
for (const i in list) copy[i] = list[i];
say(copy.length, copy.join(), copy.extra, Object.keys(copy).join());
const text = hide("añb");
for (const i in text) say(i, text[i]);
say(Object.keys(text).join(), Object.keys(text).map((k) => text[k]).join("|"));
const bytes = new Uint8Array([1, 2, 300]);
for (const i in bytes) { bytes[i] += 1; say(i, bytes[i]); }
// what a list of such names finds in other things
const names = Object.keys(places);
const other = { 0: "zero", length: "long", NaN: "not", toString: 1, "-1": "minus" };
for (const k of names) say(k, other[k], [10, 20][k], "xy"[k], (() => 1)[k], new Map([[1, 2]])[k]);
// written under one of them
const to = { length: 1, name: "n" };
for (const k of names) to[k] = k.length;
say(JSON.stringify(to), to.length, to.name);
class P { get "0"() { return "got " + this.a; } set "0"(v) { this.a = v; } constructor() { this.a = 1; } }
const p = new P();
for (const k of names) { p[k] = k + "!"; say(k, p[k]); }
say(p.a, Object.keys(p).join());
// mixed with other names, the text can be anything again
const mixed = { a: 1, 5: 2, b: 3 };
for (const k in mixed) say(k, mixed[k], [1, 2, 3][k === "a" ? "length" : k]);
const table = {};
for (const w of hide(["x", "7", "y"])) table[w] = w + w;
for (const k in table) say(k, table[k], list[k]);
// a getter on some of what a value can be
class N { constructor(n) { this.n = n; } get me() { return this; } get twice() { return this.n * 2; } }
class M extends N { constructor(n) { super(n); this.m = n; } }
const all = hide([new N(1), new M(2), 3, "four", new M(5), true]);
for (const x of all) say(typeof x.me, x.twice, x.me && x.me.n);
try { for (const x of hide([new N(1), null])) say(x.twice); } catch (e) { say(e instanceof TypeError); }
console.log(out.join("\n"));
