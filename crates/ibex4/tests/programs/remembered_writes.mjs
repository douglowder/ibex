// What a place, or the runtime, remembers about storing and finding properties by name has to hold for the next object
// too, or be forgotten in time.
const log = [];
const say = (...a) => log.push(a.map((x) => typeof x === "string" ? x : typeof x === "function" ? "function " + x.name : Object.is(x, -0) ? "-0" : x === undefined ? "undefined" : JSON.stringify(x) ?? String(x)).join(" "));
const attempt = (f) => { try { return f(); } catch (e) { return e.name; } };
const some = (...a) => a[log.length % a.length];

// ----- storing under names from a list -----
class Node { constructor(kind) { this.kind = kind; } set guarded(x) { this.got = "setter " + x; } get guarded() { return this.got; } }
const names = ["alpha", "beta", "gamma", "delta", "1", "guarded", "kind"];
const values = [1, "text", 2.5, undefined, null, -0, true, { deep: 1 }, NaN, 4294967296];
const put = (o, k, v) => { o[k] = v; return o; };
const show = (o) => Object.keys(o).map((k) => k + "=" + (Object.is(o[k], -0) ? "-0" : typeof o[k] === "object" ? JSON.stringify(o[k]) : String(o[k]))).join();
for (let round = 0; round < 3; round++) {
  for (const make of [() => ({}), () => new Node("n"), () => ({ alpha: 0, zeta: 1 }), () => Object.create(null), () => Object.create({ alpha: "above" })]) {
    const o = make();
    names.forEach((k, i) => put(o, k, values[(i * 3 + round) % values.length]));
    names.forEach((k, i) => { if (i % 2) put(o, k, values[(i + round * 2) % values.length]); });
    say(show(o), o.alpha, o.got ?? "none");
  }
}
// ----- what they inherit from changes -----
const parent = { x: 1 }, kids = [0, 1, 2].map((i) => Object.assign(Object.create(parent), { i }));
const store = (o, k, v) => attempt(() => { o[k] = v; return o[k]; });
say(store(kids[0], "added", 5), store(kids[1], "added", 6), Object.keys(kids[1]).join());
Object.defineProperty(parent, "added", { set(v) { this.seen = v; }, get() { return "from above"; }, configurable: true });
say(store(kids[2], "added", 7), kids[2].seen, Object.keys(kids[2]).join(), kids[0].added);
const more = [0, 1, 2, 3].map(() => Object.create(parent));
say(store(more[0], "free", 1), store(more[1], "free", 2));
Object.defineProperty(parent, "free", { value: "fixed", writable: false, configurable: true });
say(store(more[2], "free", 3), Object.keys(more[2]).length);
delete parent.free;
say(store(more[3], "free", 4), Object.keys(more[3]).length);
// Defining ignores what's above.
const literal = (k, v) => ({ [k]: v });
class Field { constructor(k) { this[k] = "assigned"; } set hooked(v) { this.hook = v; } }
class Defines extends Field { constructor(k) { super(k); } hooked = "defined"; }
for (const k of ["hooked", "plain", "hooked"]) say(show(literal(k, 1)), show(new Field(k)), show(new Defines(k)));
// Objects that others inherit from, with the same shapes as others.
const twins = [{ a: 1 }, { a: 2 }, { a: 3 }], heir = Object.create(twins[1]);
const read = (o, k) => o[k];
say(read(heir, "b"), read(heir, "b"), read(twins[0], "b"));
twins.forEach((t, i) => put(t, "b", "b" + i));
say(read(heir, "b"), read(heir, "b"), read(twins[2], "b"));
twins.forEach((t, i) => put(t, "b", i));
say(read(heir, "b"), read(heir, "a"));
delete twins[1].b;
say(read(heir, "b"), read(twins[1], "b"));
// Frozen, sealed, and closed.
for (const close of [Object.freeze, (o) => o]) {
  const o = close(put(put({}, "p", 1), "q", "two"));
  say(store(o, "p", 9), store(o, "r", 9), store(o, "q", 8), show(o));
}

// ----- what every object inherits -----
class Own { constructor() { this.v = 1; } }
function Old() { this.w = 2; }
class Bad extends Error {}
const makers = [() => ({}), () => ({ constructor: "mine" }), () => new Own(), () => new Old(), () => Object.create(null), () => Object.create(new Own()), () => new Bad("b"), () => new Error("e"), () => [], () => "s", () => 5, () => new Map()];
const keys = ["constructor", "toString", "hasOwnProperty", "missing", "valueOf"];
for (let round = 0; round < 2; round++) {
  for (const make of makers) {
    const o = make(), c = o.constructor;
    say(typeof c === "function" ? c.name : c, keys.map((k) => typeof o[k]).join(), o.toString === Object.prototype.toString);
  }
}
const made = [{}, new Own(), new Old(), { constructor: Own }].map((o) => { const x = new o.constructor(); return show(x) + (x instanceof Own); });
say(made);
const base = {}, under = [0, 1, 2].map(() => Object.create(base)), ask = (o) => o.constructor === Object ? "Object" : o.constructor;
say(under.map(ask));
base.constructor = "changed";
say(under.map(ask));
delete base.constructor;
say(under.map(ask), ask({}));
say(some(1), some(2));
console.log(log.join("\n"));
// Objects of one shape may inherit from different ones, and only one of those has a setter.
{
  const plain = { tag: "plain" }, told = { tag: "told", set size(x) { console.log("setter", x); } };
  const put = (o, x) => { o.size = x; return Object.keys(o).join(); };
  for (const p of [plain, plain, told, plain, told]) console.log(p.tag, put(Object.create(p), 3));
}
