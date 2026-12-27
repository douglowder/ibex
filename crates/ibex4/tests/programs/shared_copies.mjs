// Built-in functions that are written in JavaScript have a copy for each call, so that its types are known exactly. Calls
// of what can be many functions share one, and so do those that a built-in function makes.
const hide = [(x) => x][Math.floor(Math.random())];
const out = [];
const say = (...a) => out.push(a.map((x) => typeof x === "string" ? x : JSON.stringify(x) ?? String(x)).join(" "));

// ---- one place that calls many
const ways = [Array.from, Object.keys, Object.values, Object.entries, Array.of, String, Boolean, JSON.stringify, (x) => ["own", x], function (x) { return arguments.length; }, Object.fromEntries.bind(null, [["a", 1]]), Number, isNaN];
for (const w of ways) say(w("abc"), w(["x", "y"]), w([]));
const on = [Array.prototype.map, Array.prototype.filter, Array.prototype.flatMap, Array.prototype.find, Array.prototype.findIndex, Array.prototype.some, Array.prototype.every, Array.prototype.forEach, Array.prototype.findLast];
for (const m of on) say(m.call([1, 2, 3, 4], (x) => x > 2), m.call(["a", "bb"], (x, i) => x.length > i), m.call([[1], [], [2, 3]], (x) => x));
const list = [3, 1, 2], methods = ["sort", "reverse", "slice", "concat", "flat", "join", "toString", "indexOf"];
for (const m of methods) say(m, [...list][m](m === "sort" ? undefined : 1), [[3], [1, [2]]][m](m === "sort" ? undefined : [4]));
const two = hide([(l, f) => l.map(f), (l, f) => l.flatMap(f), (l, f) => l.reduce((a, x) => a + f(x), ""), (l, f) => Array.from(l, f), (l, f) => l.filter(f), (l, f) => l.sort((a, b) => f(a) < f(b) ? -1 : 1)]);
for (const f of two) say(f([1, 2, 3], (x) => x * 2), f(["b", "a"], (x) => x + "!"), f([[1], [2]], (x) => x.length));

// ---- built-in functions given to built-in functions
say([[1, 2], [3]].map((x) => Array.from(x)), ["ab", "c"].map((x) => Array.from(x)), ["ab", "c"].flatMap((x) => Array.from(x)), [["ab", "c"]].map(Array.of), [[1, [2]], [[3]]].map((x) => x.flat()), ["1", "2", "x"].map(Number), [0, 1, "", "a"].filter(Boolean));
say([{ a: 1 }, { b: [2] }].map(Object.entries), [{ a: 1 }, { b: 2 }].flatMap(Object.keys), [[["k", 1]], [["l", 2], ["m", 3]]].map(Object.fromEntries), [[1, 2, 3], [4, 5]].map((l) => l.reduceRight((a, x) => a + "-" + x)));
say(Array.from({ length: 3 }, (_, i) => Array.from({ length: i }, (_, j) => i * j)), Array.from(new Set([1, 1, 2]), String), Array.from(new Map([["a", 1]])), Array.from("añb"));
say([[3, 1, 2], ["b", "a"]].map((l) => l.sort()), [[3, 10, 2], [1]].map((l) => l.sort((a, b) => a - b)), [["x", "y"], []].map((l) => l.map((x) => l.map((y) => x + y))));
const groups = Object.groupBy(["one", "two", "three"], (x) => x.length); say(groups, [[1, 2, 3], ["a"]].map((l) => Object.groupBy(l, (x) => typeof x)));

// ---- as a method of the program's own
const own = [3, 1, 2], last = ["x", "y"]; own.toString = Array.prototype.toSorted; last.toString = () => last.findLast(() => true);
let refused = 0; for (const x of [own, last]) try { say(x + "", `${x}`); } catch (e) { refused += e instanceof TypeError; } say(refused);
class Shelf { constructor(...x) { this.items = x; } [Symbol.iterator]() { return this.items.values(); } } Shelf.prototype.each = function (f) { return Array.from(this, f); };
say(new Shelf(1, 2).each((x) => x + 1), new Shelf("a").each((x) => [x]), [...new Shelf(3, 4)], Array.from(new Shelf(5)), Math.max(...new Shelf(6, 7)));
const tools = { from: Array.from, keys: Object.keys, of: (x) => [x], none: () => [] };
for (const k in tools) say(k, tools[k]({ length: 1, 0: "z" }), tools[k]("pq"));

// ---- functions bound to something, and called through others
const bound = [Array.prototype.map.bind([1, 2]), Array.prototype.filter.bind([1, 2]), ((n, x) => [n, typeof x]).bind(null, 5), Array.prototype.slice.bind([7, 8, 9], 1)];
for (const f of bound) say(f((x) => x > 1), f((x) => x + 1));
const add = function (a, b, c) { return [this?.n, a, b, c]; }; const adds = [add.bind({ n: 1 }), add.bind({ n: 2 }, 3), add.bind(undefined, 4, 5), add.bind({ n: 6 }, 7).bind({ n: 8 }, 9)];
for (const f of adds) say(f("x", "y"), f.call({ n: 0 }, "z"), f.apply(null, [1, 2, 3]));
const later = (f, ...a) => (...b) => f(...a, ...b); say(later(Array.of, 1, 2)(3), later(Math.max, 5)(4, 9), later((...x) => x.map((y) => y + 1), 1)(2, 3));
const compose = (...fs) => (x) => fs.reduce((y, f) => f(y), x); say(compose(Object.entries, (l) => l.flat(), (l) => l.map(String), (l) => l.join("+"))({ a: 1, b: 2 }), compose((x) => x + 1, String, Array.from)(41));

// ---- copies in copies
const deep = [[["a", 1], ["b", 2]], [["c", [3, 4]]]];
say(deep.map((l) => l.map(([k, v]) => [v].flatMap((x) => Array.from([x].flat(), (y) => k + y)))), deep.flatMap((l) => l.flatMap((x) => x)).filter((x) => typeof x === "string").map((x) => Array.from(x + x).map((c) => c + "'")));
say("a-b_c".split(/[-_]/).map((s) => s.replace(/./g, (c) => ["<" + c].concat([">"]).flatMap((x) => [x, x]).join(""))), "x1y22".replace(/\d+/g, (d) => Array.from(d, Number).reduce((a, b) => a + b, 0)));
let caught = []; for (const f of [() => [1].map(5), () => [3, 2].sort("x"), () => Array.from(null), () => hide([Array.from, 1])[1]("a"), () => [1].flatMap(undefined), () => Array.prototype.map.call(null, (x) => x)]) try { caught.push(f()); } catch (e) { caught.push(e.constructor.name); } say(caught);
console.log(out.join("\n"));
