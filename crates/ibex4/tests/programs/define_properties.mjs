// `Object.defineProperties`, descriptors that inherit, and `Error.captureStackTrace`.
const tell = (f) => { try { return f(); } catch (e) { return e.name + ": " + e.message; } };
const o = { a: 1, b: 2 };
console.log(Object.defineProperties(o, { a: { enumerable: false }, b: { value: 5, writable: false }, c: { value: 3 }, d: { get() { return this.b + 4; }, enumerable: true } }) === o, o.a, o.b, o.c, o.d, Object.keys(o), JSON.stringify(o));
console.log(tell(() => { o.b = 6; return o.b; }), tell(() => { o.c = 1; }), tell(() => { o.d = 1; }), tell(() => { delete o.c; }), o.a = 7);
for (const x of [1, "x", null, undefined]) console.log(tell(() => Object.defineProperties(x, { a: { value: 1 } })), "|", tell(() => Object.defineProperties({}, x)), "|", tell(() => Object.defineProperty({}, "a", x)), "|", tell(() => Object.defineProperty(x, "a", { value: 1 })));
const p = {}; console.log(tell(() => Object.defineProperties(p, { x: { value: 1 }, y: 5 })), p.x);
const q = {}; Object.defineProperty(q, "f", { value: 1 }); console.log(tell(() => Object.defineProperties(q, { g: { value: 2 }, f: { value: 3 } })), q.g, q.f);
console.log(tell(() => Object.defineProperties({}, { a: { get: 5 } })), "|", tell(() => Object.defineProperties({}, { a: { value: 1 }, b: { value: 1, get() { } } })));
const names = ["one", "two"], all = {}; for (const n of names) all[n] = { value: n, enumerable: true }; console.log(Object.defineProperties({}, all));
const tag = Symbol("tag"), t = Object.defineProperties({}, { [tag]: { value: 5 }, x: { value: 1 }, [Symbol.toStringTag]: { get() { return "T"; } } }); console.log(t[tag], t.x, String(t));
console.log(Object.defineProperties([1, 2], { x: { value: 3, enumerable: true } }), Object.defineProperties(function g() { }, { x: { value: 3 } }).x);
const from = Object.create({ up: { value: 1 } }); from.own = { value: 2 }; const u = Object.defineProperties({}, from); console.log(u.up, u.own);
console.log(Object.keys(Object.defineProperties({}, { b: { value: 1, enumerable: true }, 2: { value: 1, enumerable: true }, 1: { value: 1, enumerable: true } })));
// What a descriptor inherits counts, and its getters run once, in the language's order.
const order = []; class Way { get value() { order.push("value"); return 11; } get enumerable() { order.push("enumerable"); return true; } get writable() { order.push("writable"); return false; } get configurable() { order.push("configurable"); return false; } }
const w = Object.defineProperty({}, "x", new Way()); console.log(w, order.join(), tell(() => { w.x = 1; }), tell(() => { delete w.x; }));
const getter = Object.create({ get() { return "inherited"; } }); console.log(Object.defineProperty({}, "y", getter).y);
class Point { constructor(x, y) { Object.defineProperties(this, { x: { value: x, enumerable: true }, y: { value: y }, sum: { get: () => x + y, enumerable: false } }); } }
const points = [1, 2, 3].map((i) => new Point(i, i * i)); console.log(points.map((k) => k.sum + k.x + k.y), points.map((k) => Object.keys(k).join()), tell(() => { points[0].x = 5; }), points[0].x);
// ---- captureStackTrace
const line = (e) => e.stack.split("\n")[0];
class Mine extends Error { constructor(m) { super(m); this.name = "Mine"; Error.captureStackTrace(this, Mine); } }
const e = new Mine("hello"); console.log(line(e), typeof e.stack, Object.keys(e), e.message, e instanceof Error);
const plain = {}; console.log(Error.captureStackTrace(plain), line(plain), Object.keys(plain), "stack" in plain);
for (const x of [{ name: "N", message: "msg" }, { message: "only" }, { name: "OnlyName" }, { name: "", message: "x" }, { name: 5, message: null }]) { Error.captureStackTrace(x, tell); console.log(line(x)); }
console.log(tell(() => Error.captureStackTrace(5)), tell(() => Error.captureStackTrace()), typeof Error.captureStackTrace, Error.captureStackTrace.length, Error.captureStackTrace.name, tell(() => Error.captureStackTrace(Object.freeze({ a: 1 }))));
const calls = [], said = { get name() { calls.push("name"); return "N"; }, get message() { calls.push("message"); return { toString() { calls.push("text"); return "M"; } }; } }; Error.captureStackTrace(said); console.log(line(said), calls.join());
class G extends Error {
  constructor(m, at) {
    super(m); this.name = "G"; this.at = at ?? undefined; this.where = at ? [at] : undefined;
    Object.defineProperties(this, { message: { writable: true, enumerable: true }, name: { enumerable: false }, where: { enumerable: false } });
    if (at) Object.defineProperty(this, "stack", { value: `at ${at}`, writable: true, configurable: true }); else if (Error.captureStackTrace != null) Error.captureStackTrace(this, G); else Object.defineProperty(this, "stack", { value: Error().stack, writable: true, configurable: true });
  }
  get [Symbol.toStringTag]() { return "G"; }
  toString() { return this.message + (this.where ? " (" + this.where.join() + ")" : ""); }
}
for (const g of [new G("gm"), new G("two", 5)]) { console.log(Object.keys(g), g.message, g.name, String(g), Object.prototype.toString.call(g), line(g), JSON.stringify(g)); g.message = "changed"; console.log(g.message, String(g)); }
