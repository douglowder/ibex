// Spread arguments in `new` and `super`.
const log = (...a) => console.log(...a);
class P { constructor(x, y = 5, ...more) { this.x = x; this.y = y; this.more = more; } sum() { return this.x + this.y + this.more.reduce((a, b) => a + b, 0); } }
const xs = [1, 2, 3, 4]; log(new P(...xs), new P(...xs).sum(), new P(...[7]), new P(9, ...xs).sum(), new P(...xs, ...xs, 1).sum(), new P(...[]).x, new P(...new Set([4, 5])), new P(...'ab'));
class Q extends P { constructor(...args) { super(...args); this.n = args.length; } } log(new Q(1, 2, 3), new Q(1).sum(), new Q(...xs, 5));
class R extends P { constructor(a, ...args) { super(a * 2, ...args.map((x) => x * 2)); } } log(new R(1, 2, 3), new R(4));
class E1 extends Error { constructor(...args) { super(...args); this.name = 'E1'; } } const e = new E1('oops', { cause: 'why' }); log(e.message, e.cause, e.name, String(e), e instanceof Error); const e0 = new E1(); log(e0.message === '', 'message' in e0, Object.hasOwn(e0, 'message'), 'cause' in e0);
class E2 extends E1 { constructor(code, ...rest) { super(...rest); this.code = code; } } const e2 = new E2(404, 'gone'); log(e2.message, e2.code, e2.name, `${e2}`);
class V3 { constructor(x, y, z) { this.x = x; this.y = y; this.z = z; } add(o) { return new V3(...[this.x + o.x, this.y + o.y, this.z + o.z]); } } let v = new V3(...[0, 0, 0]); for (let i = 0; i < 100; i++) v = v.add(new V3(...[i, 1, 0.5])); log(v);
const pts = [[1, 2, 3], [4, 5, 6]].map((p) => new V3(...p)); log(pts, new V3(...[1])); const mk = (C, ...a) => new C(...a); log(mk(V3, 1, 2, 3));
class Cnt { static made = 0; constructor(...tags) { Cnt.made++; this.tags = tags; } has(t) { return this.tags.includes(t); } } log(new Cnt(...'hello').has('l'), new Cnt().has('l'), Cnt.made);
const order = []; const t = (x) => { order.push(x); return x; }; new P(t(1), ...[t(2), t(3)], t(4)); log(order); try { new P(...5); } catch (x) { log(x.name, x.message); } try { new P(1, ...undefined, 2); } catch (x) { log(x.name, x.message); }
// The rest of a call's arguments
const rest = (a, ...r) => r.length + ':' + r.map((x) => x === undefined ? 'u' : x + 1).join(); log(rest(...xs), rest(...[]), rest(0, ...xs), rest(...[1]), rest(...[1, , 3])); const only = (...r) => r.map((x) => x * 2).reduce((a, b) => a + b, 0); log(only(...xs), only(...[]), only(1.5, ...xs));
