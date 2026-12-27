// Built-ins that a function of the library does, called with something else for each class that is made: every case has
// to go through the one that is compiled.
const hide = (x) => [x, "?"].at(0);
const out = [];
const say = (...a) => out.push(a.map((x) => typeof x === "string" ? x : JSON.stringify(x)).join(" "));

// The options of an error.
class Problem extends Error {
  constructor(message, options) { super(message, options); }
}
class Plain extends Problem { constructor() { super("plain"); } }
class None extends Problem { constructor() { super("none", null); } }
class Caused extends Problem { constructor(by) { super("caused", { cause: by }); } }
for (const e of [new Caused("x"), new Plain(), new None(), new Caused(undefined)]) say(e.message, "cause" in e, e.cause ?? "-");

// Replacing with a function.
class Text {
  constructor(text, by, how) { this.text = text.replace(by, how); }
}
class One extends Text { constructor(t) { super(t, /(b)/g, (all, x) => `<${x}${x.length}>`); } }
class Two extends Text { constructor(t) { super(t, /(a)(z)?/g, (all, x, y) => `<${x}|${y === undefined ? "no" : y.length}>`); } }
class Word extends Text { constructor(t) { super(t, "bc", (all, at) => `<${all}${at + 1}>`); } }
class Named extends Text { constructor(t) { super(t, /(?<first>a)/, (all, x, at, whole, groups) => `<${groups.first}${at}${whole.length}>`); } }
class With extends Text { constructor(t) { super(t, /c/, "[$&]"); } }
for (const C of [One, Two, Word, Named, With]) say(C.name, new C("abcabz").text);
class All { constructor(text, by, how) { this.text = text.replaceAll(by, how); } }
class AllOne extends All { constructor(t) { super(t, /b/g, (x) => x.toUpperCase()); } }
class AllWord extends All { constructor(t) { super(t, "b", (x, at) => at.toFixed(1)); } }
say(new AllOne("abcb").text, new AllWord("abcb").text);

// JSON.
class Written { constructor(x, how, space) { this.text = JSON.stringify(x, how, space); } }
class ByNames extends Written { constructor(x) { super(x, ["a"]); } }
class ByFunction extends Written { constructor(x) { super(x, (k, v) => typeof v === "number" ? v + 1 : v, 1); } }
class Simply extends Written { constructor(x) { super(x); } }
say(new ByNames({ a: 1, b: [2] }).text, new ByFunction({ a: 1, b: [2], c: "x" }).text, new Simply({ d: { e: null } }).text);
class Read { constructor(text, how) { this.value = JSON.parse(text, how); } }
class ReadSimply extends Read { constructor(t) { super(t); } }
class ReadDates extends Read { constructor(t) { super(t, (k, v) => k === "at" ? new Date(v) : v); } }
say(new ReadSimply('{"at":5}').value.at + 1, new ReadDates('{"at":5}').value.at.getTime() + 2, new ReadDates('[{"at":"1970-01-02"}]').value[0].at.toISOString());

// Lists in lists.
class Flat { constructor(list, depth) { this.list = list.flat(depth); } }
class FlatOnce extends Flat { constructor() { super([[1, 2], ["x"]]); } }
class FlatTwice extends Flat { constructor() { super([[{ a: 1 }, [{ a: 2 }]]], 2); } }
class FlatThen extends Flat { constructor() { super([[true], [[false]]], 1); } }
say(new FlatOnce().list, new FlatTwice().list.map((x) => x.a), new FlatThen().list);

// Sorting, with a function or without one, and with something missing.
class Sorted { constructor(list, by) { this.list = list.sort(by); } }
class ByNumber extends Sorted { constructor() { super([10, 9, 1], (a, b) => a - b); } }
class ByText extends Sorted { constructor() { super(["b", "a", "10", "9"]); } }
class Missing extends Sorted { constructor() { super([3, undefined, 1], (a, b) => b - a); } }
say(new ByNumber().list, new ByText().list, new Missing().list.map((x) => x ?? "-"));

// Functions bound to something.
class Bound { constructor(f, x) { this.f = f.bind(null, x); } }
class BoundTwo extends Bound { constructor() { super((a, b) => a + b, 1); } }
class BoundRest extends Bound { constructor() { super((...a) => a.length, "x"); } }
say(new BoundTwo().f(2), new BoundRest().f(1, 2, 3));

// Things to wait for.
class Later { constructor(x) { this.p = Promise.resolve(x); } }
class LaterThen extends Later { constructor() { super({ then(ok) { ok("then"); } }); } }
class LaterText extends Later { constructor() { super("text"); } }
class LaterPromise extends Later { constructor() { super(new Promise((ok) => ok({ n: 1 }))); } }
class Each { constructor(from) { this.from = from; this.all = this.go(from); } async go(from) { const all = []; for await (const x of from) all.push(x); return all; } }
class EachOf extends Each { constructor() { super([Promise.resolve(1), 2]); } }
class EachStream extends Each { constructor() { super((async function* () { yield "a"; yield "b"; })()); } }
(async () => {
  say(await new LaterThen().p, await new LaterText().p, (await new LaterPromise().p).n, await new EachOf().all, await new EachStream().all);
  // The same with a function that is called with one of several names.
  const table = { one: [/(\w)-(\w)/g, (all, a, b) => b + a], two: ["-", (all, at) => at], three: [/-/, "+"] };
  for (const name in table) { const [by, how] = table[name]; say(name, "a-b-c".replace(by, how)); }
  console.log(out.join("\n"));
})();
