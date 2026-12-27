// Properties that are a getter or a setter for some of the values that reach a place, and something else for the others.
const log = [];
const say = (...a) => log.push(a.map((x) => typeof x === "string" ? x : x === undefined ? "undefined" : JSON.stringify(x) ?? String(x)).join(" "));
const attempt = (f) => { try { return f(); } catch (e) { return e.name; } };
let reads = 0;

class Box {
  constructor(...items) { this.items = items; }
  get first() { reads++; return this.items[0]; }
  get last() { reads++; return this.items[this.items.length - 1]; }
  set last(x) { this.items[this.items.length - 1] = x; }
  set only(x) { this.items = [x]; }
}
class Sub extends Box { extra() { return this.last; } }
class Over extends Box { get first() { return "over " + super.first; } }
class Leaf { constructor(n) { this.n = n; } }
class Plain { constructor(a, b) { this.first = a; this.last = b; } }
class Late { constructor() { this.x = 1; } }
class Two { get first() { return "two"; } }
function Old(a) { this.items = [a]; }
Object.defineProperty(Old.prototype, "first", { get() { return "old " + this.items[0]; }, enumerable: true, configurable: true });

const own = new Box(1, 2, 3);
Object.defineProperty(own, "first", { value: "its own", writable: true, enumerable: true, configurable: true });
const made = Object.create(Box.prototype, undefined);
made.items = ["made", "by hand"];
const frozen = Object.freeze(new Box("cold"));
const values = [
  new Box(1, 2), new Sub("a", "b", "c"), new Over(5), new Leaf(1), new Plain("p", "q"), new Late(), new Two(), new Old("o"), own, made, frozen,
  { first: "f", last: "l" }, { items: [9] }, { get first() { return "literal " + this.k; }, k: 1 }, 5, "text", true, [1, 2], () => 1, null, undefined, new Box(), Object.create(null), new Map([[1, 2]]),
];
// One place for all.
for (const round of [0, 1]) {
  for (const x of values) {
    say(round, attempt(() => x.first), attempt(() => x.last), attempt(() => x?.first), attempt(() => { const { last = "none" } = x; return last; }));
  }
}
say(reads);
// Writing through one place.
for (const x of values) {
  if (typeof x === "function" || Array.isArray(x)) continue;
  say(attempt(() => { x.last = 7; return x.last; }), attempt(() => { x.only = 8; return x.items ?? x.only; }), attempt(() => { x.first = "set"; return x.first; }));
}
// Only some of the objects have one, and calls and conditions go by it.
const walk = (x, n = 0) => x && x.last ? walk(x.last, n + 1) : n;
say(walk(new Box(1, new Box(2, new Leaf(3)))), walk(new Leaf(1)), walk(new Sub(new Box(new Plain(1, new Box(0))))), walk(4));
const calls = [new Box((x) => x + 1), { first: (x) => x * 2 }, new Sub((x) => "sub " + x)].map((x) => x.first(20));
say(calls);
// The getter changes what the other side of a test sees.
class Count { constructor() { this.n = 0; } get next() { return ++this.n; } }
const c = new Count(), d = { next: 10 };
const sums = [];
for (let i = 0; i < 6; i++) { const x = i % 2 ? c : d; sums.push(x.next + x.next); }
say(sums, c.n);
// Getters that come and go on what others inherit from.
const base = { x: 1 }, child = Object.create(base), other = { x: "other" };
const see = () => [child, other, base, 3].map((o) => String(o.x)).join();
say(see());
Object.defineProperty(base, "x", { get() { return "got " + (this === child); }, configurable: true });
say(see());
delete base.x;
say(see());
base.x = "back";
say(see());
Object.defineProperty(child, "x", { get: () => "child's", configurable: true });
say(see(), Object.keys(child).length);
console.log(log.join("\n"));
