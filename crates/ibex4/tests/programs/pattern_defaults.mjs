// Default values in patterns can use the names that the same pattern has bound before them, and only those.
const hide = [(x) => x][Math.floor(Math.random())];
const out = [], say = (...a) => out.push(a.map((x) => typeof x === "string" ? x : JSON.stringify(x) ?? String(x)).join(" "));
const lists = hide([["10px", "5px", "0"], ["1px"], ["1", "2"], [], ["1", "2", "3", "4"], [undefined, "x", null]]);
for (const l of lists) {
  const [t, r = t, b = t, l2 = r] = l; say(t, r, b, l2);
  let [a, c = a + "!", d = c + "?"] = l; c += "."; say(a, c, d);
  var [e, g = e, ...rest] = l; say(e, g, rest);
  let x, y, z; [x, y = x, z = y] = l; say(x, y, z);
  const o = {}; [o.p, o.q = o.p, o.r = [o.p, o.q].length] = l; say(o);
}
const f = ([a, b = a, { c = b, d = c + a } = {}], { e = b, f: [g = e, h = g] = [], ...more } = {}) => [a, b, c, d, e, g, h, more];
say(f([1])); say(f([1, 2], { e: 3 })); say(f([1, 2, { c: 4 }], { f: [5] })); say(f([1, undefined, { d: 6 }], { f: [undefined, 7], z: 8 }));
for (const [k, v = k, w = [k, v]] of hide([["a", 1], ["b"], ["c", undefined, 3]])) say(k, v, w);
for (const { id, name = "n" + id, list: [first = name, second = first] = [] } of hide([{ id: 1 }, { id: 2, name: "two" }, { id: 3, list: ["x"] }])) say(id, name, first, second);
const { p, q = p, s: { u = q, w = u + 1 } = {}, [hide("key")]: named = w } = hide({ p: 1 }); say(p, q, u, w, named);
// closures in default values see the variables themselves
const [m, get = () => m, set = (v) => { count = v; return count; }] = hide([5]); let count = 0; say(get(), set(3), count);
let [n, more = () => ++n] = hide([1]); more(); more(); say(n);
function late([a, b = () => c, c = 2]) { return b() + a; } say(late([1]), late([1, () => 5]));
// names that are bound later aren't there yet
const early = [
  () => { const [a = b, b] = hide([]); return a; }, () => { const [a = b, b] = hide([1, 2]); return a + b; },
  () => { let [a = a] = hide([]); return a; }, () => { const { a = b, b = 1 } = hide({}); return a; }, () => { const { a = b, b = 1 } = hide({ a: 5 }); return a + b; },
  () => (([a = b, b]) => a)(hide([])), () => { var [a = b, b] = hide([]); return a; }, () => { const [a, b = () => c, c = b()] = hide([1]); return c; }, () => { const [a, b = () => c, c = 7] = hide([1]); return b(); },
];
for (const e of early) try { say(e()); } catch (x) { say(x.constructor.name, x.message); }
// what runs in a default value, and in which order
const log = []; const note = (x, v) => { log.push(x); return v; };
{ const [a = note("a", 1), b = note("b", a + 1), c = note("c", a + b)] = hide([undefined, 5]); say(a, b, c, log.splice(0)); }
{ const it = { *[Symbol.iterator]() { try { yield note("1", 1); yield note("2", undefined); yield note("3", 3); } finally { log.push("end"); } } }; const [a, b = note("default " + a, a)] = it; say(a, b, log.splice(0)); try { const [c, d = nothing(c)] = it; function nothing(x) { throw new Error("no " + x); } } catch (e) { say(e.message, log.splice(0)); } }
const area = ([[x0, y0], [x1 = x0 + 1, y1 = y0 + 1] = []]) => (x1 - x0) * (y1 - y0); say(area([[1, 2]]), area([[1, 2], [4]]), area([[1, 2], [4, 6]]));
let i = 0; const box = {}; [box[i++] = i, box[i++] = box[0]] = hide([]); say(box, i); let aa = 1, bb = 2; [aa, bb = aa] = [bb, undefined]; say(aa, bb); [aa, bb] = [bb, aa]; say(aa, bb);
// parameters see each other in the same way
{
const t = (f) => { try { say(f()); } catch (e) { say(e.constructor.name, e.message); } };
t(() => ((a = b, b) => a)()); t(() => ((a = b, b = 1) => a)(5)); t(() => ((a, b = a) => b)(5)); t(() => ((a = a) => a)()); t(() => ((a = () => b, b = 3) => a())());
t(() => ((a = (() => b)(), b = 3) => a)()); t(() => (([a = b, b]) => a)(hide([]))); t(() => (({ a = b, b }) => a)(hide({ b: 1 }))); t(() => ((a = (b = 5), b) => a + b)()); t(() => (([x] = [x]) => x)()); t(() => (([x] = [x]) => x)([3]));
function ff(a, b = a, [c = b + 1, d = c] = [], { e = d, ...r } = {}) { a++; var b; return [a, b, c, d, e, r]; } t(() => ff(1)); t(() => ff(1, 2, [3], { z: 1 }));
function g(a, b = () => a) { a = 7; return b(); } t(() => g(1));
function k(a = k.length, b = typeof c, c) { return [a, b, c].join(); } t(() => k()); t(() => k(1, 2, 3)); function m(x = x1) { var x1 = 5; return x; } var x1 = "outer"; t(() => m());
}
console.log(out.join("\n"));
