// Functions that `bind` makes.
const any = (x) => [x][Math.random() < 2 ? 0 : 1];
const say = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ": " + e.message); } };
function who(a, b) { return [this && this.name, a, b]; }
const o = { name: "o", who, get: () => 1 }, p = { name: "p" };
say(() => who.bind(o)(1, 2)); say(() => who.bind(o, 1)(2)); say(() => who.bind(o, 1, 2)(3)); say(() => who.bind(o, 1, 2, 3)()); say(() => who.bind(o, 1, 2, 3, 4)()); say(() => who.bind()(1));
say(() => who.bind(o).call(p, 5)); say(() => who.bind(o).apply(p, [6, 7])); say(() => who.bind(o).bind(p, 8)(9)); say(() => o.who.bind(p)(1)); say(() => who.bind(null, 1)(2)); say(() => ((a) => a).bind(o, 3)());
class Router { constructor(n) { this.n = n; this.match = this.find.bind(this); } find(m, path) { return `${this.n} ${m} ${path}`; } #secret = 5; peek() { return this.#secret; } }
const r = new Router(7), { match } = r; say(() => match("GET", "/a")); say(() => r.match("GET", "/b")); say(() => r.peek.bind(r)()); say(() => [1, 2].map(r.find.bind(r, "GET")));
const rest = function (...all) { return all.length + ":" + all.join(); }, args = function () { return arguments.length; }, many = (a, b, c, d, e, f, g, h) => [a, b, c, d, e, f, g, h].join();
say(() => rest.bind(null, 1, 2)(3, 4)); say(() => rest.bind(null)()); say(() => args.bind(null, 1)(2, undefined)); say(() => many.bind(null)(1, 2, 3, 4, 5, 6, 7, 8)); say(() => many.bind(null, 1)(2, 3, 4, 5, 6, 7, 8, 9));
say(() => Math.max.bind(null, 5)(3, 9)); say(() => Array.prototype.slice.bind([1, 2, 3])(1)); const has = Object.prototype.hasOwnProperty.bind(p); say(() => has("name") + "" + has("x"));
const log = console.log.bind(console, "logged:"); log(1, "a"); log(); const push = [].push.bind(any([1])); say(() => push(2, 3));
const either = any(true) ? who : rest; say(() => either.bind(o, 1)(2, 3)); const none = any(null); say(() => none.bind(o)); say(() => any({}).bind(o)); say(() => who.bind(o) === who.bind(o)); say(() => typeof who.bind(o));
let n = 0; const add = function (k) { n += k; return this; }, by = add.bind(3, 2); for (let i = 0; i < 1000; i++) by(); say(() => n); say(() => typeof by() + by());
const later = []; for (const x of ["a", "b"]) later.push(who.bind({ name: x }, x)); say(() => later.map((f) => f("z").join("-")).join());
async function wait(x) { return this.name + x; } wait.bind(p, 1)().then((x) => console.log(x)); function* gen(a) { yield this.name; yield a; } say(() => [...gen.bind(p, 2)()]);
const thrower = function () { throw new Error(this.name); }.bind(p); say(thrower); say(() => (function f(k) { return k ? f(k - 1) + 1 : 0; }).bind(null, 5)());
