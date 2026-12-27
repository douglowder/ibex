// Loops over the names of an object, which the compiler looks at once for each name that it knows. A list of names is
// the program's own, so it can be anything by the time that a loop goes over it. An object can have other names too, and
// it can lose some while the loop is running.
const hide = [(x) => x][Math.floor(Math.random())];
const out = [];
const say = (...a) => out.push(a.map((x) => typeof x === "string" ? JSON.stringify(x) : typeof x === "function" ? "function" : String(x)).join(" "));

// ---- changed lists
function show(o, more) {
  const keys = Object.keys(o);
  if (more) keys.push(more);
  const all = [];
  for (const k of keys) all.push(k + "=" + o[k]);
  return all.join(" ");
}
say(show({ p: 1 }, ""), show({ q: 2, r: 3 }, "zz"), show({ p: 5 }, "q"));
function swap(o) {
  const keys = Object.keys(o);
  keys[0] = "zz";
  let s = "";
  for (const k of keys) s += k + ":" + (o[k] === undefined ? "none" : o[k]) + ";";
  return s;
}
say(swap({ a: 1, b: 2 }), swap({ c: 3 }));
function other(o, f) {
  const keys = Object.keys(o);
  f(keys);
  let s = "";
  for (const k of keys) s += k + ":" + (o[k] === undefined ? "none" : o[k]) + ";";
  return s;
}
say(other({ a: 1, b: 2 }, (l) => l.push("yy")), other({ c: 3 }, (l) => l.unshift("xx", "a")), other({ d: 4 }, (l) => l.sort()));
const copy = (o, extra) => { const to = {}; const names = Object.keys(o); names.push(extra); for (const n of names) to[n] = o[n]; return to; };
say(JSON.stringify(copy({ a: 1, b: 2 }, "zip")), "zip" in copy({ a: 1 }, "zip"), JSON.stringify(copy({ c: 3 }, "a")));
const kept = [];
function later(o) { const keys = Object.keys(o); kept.push(keys); let n = 0; for (const k of keys) { n += o[k] ?? 100; if (n < 50) kept[0].push("later"); } return n; }
say(later({ a: 1, b: 2 }), later({ a: 3 }), kept.length, kept[0].length);
const filtered = (o) => { let s = ""; for (const k of Object.keys(o).filter((k) => k !== "b").concat("b2")) s += k + String(o[k]); return s; };
say(filtered({ a: 1, b: 2, c: 3 }), filtered({ b: 2 }));

// ---- names that nobody wrote down
class Thing {
  constructor(from) { this.kind = "thing"; this.n = 1; for (const k in from) this[k] = from[k]; }
  method() { return "method " + this.n; }
  get double() { return this.n * 2; }
}
function dump(x, skip) {
  const all = [];
  for (const k in x) {
    if (!Object.prototype.hasOwnProperty.call(x, k)) continue;
    if (k === skip) { all.push("(" + k + ")"); continue; }
    const v = x[k];
    if (k === "n") all.push("n:" + (typeof v === "number" ? v + 1 : "?" + v));
    else if (Array.isArray(v)) all.push(k + ":[" + v.length + "]");
    else if (typeof v === "object" && v !== null) all.push(k + ":{" + dump(v, skip) + "}");
    else all.push(k + ":" + typeof v + ":" + v);
  }
  return all.join();
}
const texts = ['{"a":1,"n":5,"list":[1,2],"in":{"n":"six","b":null}}', '{"kind":"other","z":true,"method":"own"}', '{"0":"zero","n":2,"-1":3}'];
for (const t of texts) {
  const from = JSON.parse(hide(t)), x = new Thing(from), y = new Thing(x);
  say(dump(x, "a"), dump(y, "kind"), y.double, typeof y.method, typeof y.method === "function" ? y.method() : y.method);
}

// ---- names that go away and come back
function strip(x, gone) {
  const all = [];
  for (const k in x) {
    all.push(k + "=" + x[k]);
    delete x[gone];
    all.push(typeof x[k], k in x, x[gone] === undefined);
  }
  return all.join();
}
class Named { constructor() { this.size = 1; this.toString = "own"; this.last = 2; } size() { return "inherited"; } }
say(strip({ size: 1, b: 2 }, "size"), strip(new Named, "size"), strip(new Named, "last"), strip(JSON.parse(hide('{"size":3,"q":1}')), "q"));
function empty(x) { let n = 0; for (const k of Object.keys(x)) { delete x[k]; n += x[k] === undefined ? 1 : 100; if (k === "back") x.back = 5; } return n + ":" + Object.keys(x).join(); }
say(empty({ a: 1, b: 2 }), empty({ back: 1, c: 2 }), empty(new Named));
function grow(x) { let s = ""; for (const k in x) { s += k; if (s.length < 9) x["new" + k] = 1; x.also = s; } return s + Object.keys(x).join(); }
say(grow({ a: 1, b: 2 }), grow({ also: 0, c: 3 }));

// ---- getters, and what other objects have
const lazy = { get first() { return this.count = (this.count ?? 0) + 1; }, second: 2, get third() { return "3"; } };
for (const k of Object.keys(lazy)) say(k, lazy[k], lazy[k]);
for (const k in lazy) if (k !== "first") say(k, lazy[k]);
const child = Object.create({ up: 1, over: "above" });
child.over = 2; child.own = 3;
for (const k in child) say(k, child[k], Object.hasOwn(child, k));

// ---- many names and many objects
const big = {};
for (let i = 0; i < 90; i++) big["k" + i] = i % 7 ? i : "s" + i;
let numbers = 0, letters = "";
for (const k in big) { const v = big[k]; if (typeof v === "number") numbers += v; else letters += v; if (k === "k3") big[k] = 1000; }
say(numbers, letters, big.k3);
const wide = { a0: 1, a1: 2, a2: 3, a3: 4, a4: 5, a5: 6, a6: 7, a7: 8, a8: 9, a9: 10, b0: 1, b1: 2, b2: 3, b3: 4, b4: 5, b5: 6, b6: 7, b7: 8, b8: 9, b9: 10, c0: 1, c1: 2, c2: 3, c3: 4, c4: 5, c5: 6, c6: 7, c7: 8, c8: 9, c9: 10, d0: 1, d1: 2, d2: 3, d3: 4, d4: 5, d5: 6, d6: 7, d7: 8, d8: 9, d9: 10, e0: 1, e1: 2, e2: 3, e3: 4, e4: 5, e5: 6, e6: 7, e7: 8, e8: 9, e9: 10, f0: 1, f1: 2, f2: 3, f3: 4, f4: 5, f5: 6, f6: 7, f7: 8, f8: 9, f9: 10, g0: "x", g1: null, g2: 2.5, g3: [1], g4: true, g5: 6, g6: 7, g7: 8, g8: 9, g9: 10 };
const twice = (o) => { const to = {}; for (const k of Object.keys(o)) { const v = o[k]; to[k] = typeof v === "number" ? v * 2 : k === "g3" ? [...v, 2] : v; } return to; };
say(JSON.stringify(twice(wide)), JSON.stringify(twice({ g3: [5], g1: 7 })), twice(twice(wide)).f9);
console.log(out.join("\n"));
{
  const hide = (x) => (Date.now() > 0 ? x : "");
  const gone = { a: 1, b: 2, c: 3 };
  for (const k of Object.keys(gone)) {
    delete gone[hide("b")];
    console.log(k, gone[k] === undefined ? "gone" : gone[k] + 1);
  }
}
{
  // Names written, deleted and listed.
  const drop = (o, k) => { const seen = []; for (const n in o) { if (n !== k) delete o[hide(n === "a" ? "b" : "zz")]; const x = o[n]; seen.push(x === undefined ? "gone" : x); } return seen.join(); };
  console.log(drop({ a: 1, b: 2, c: 3 }, "c"), drop({ a: 1, b: 2 }, "b"));
  const left = (o, k) => { const names = Object.keys(o); delete o[k]; return names.map((n) => (o[n] === undefined ? "gone" : typeof o[n])).join(); };
  console.log(left({ a: 1, b: 2, c: 3 }, hide("b")), left({ a: 1, b: "x" }, hide("a")));
  const sum = (o, k) => { const names = Object.keys(o); delete o[k]; let s = 0; for (const n of names) { const x = o[n]; s += x === undefined ? 100 : x; } return s; };
  console.log(sum({ a: 1, b: 2, c: 3 }, hide("b")), sum({ a: 1, b: 2 }, hide("zz")));
}
// Names that nobody knows before, deleted while a loop goes over them or before it.
{
  const any = (s) => s.split("").reverse().reverse().join("");
  const sum = (t, gone) => { const names = Object.keys(t); delete t[any(gone)]; let s = ""; for (const n of names) { const x = t[n]; s += x === undefined ? "gone " : x + " "; } return s; };
  const make = () => { const t = {}; for (const n of ["a", "b", "c"]) t[any(n)] = n.charCodeAt(0); return t; };
  console.log(sum(make(), "b"), sum(make(), "zz"));
  const during = (t) => { let s = ""; for (const n of Object.keys(t)) { const x = t[n]; s += x === undefined ? "gone " : x + " "; delete t[any("c")]; } return s; };
  console.log(during(make()));
  const inside = (t) => { let s = ""; for (const n in t) { delete t[any("b")]; const x = t[n]; s += x === undefined ? "gone " : x + " "; } return s; };
  console.log(inside(make()));
}
