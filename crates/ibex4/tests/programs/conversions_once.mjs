// What turns an object into a text or a number can be any of its methods, or of what's in it, and can change anything.
const hide = [(x) => x][Math.floor(Math.random())];
const out = [];
const say = (...a) => out.push(a.map((x) => typeof x === "string" ? JSON.stringify(x) : String(x)).join(" "));
let calls = 0;

// ---- many objects of many kinds in the same places
class Money { constructor(n) { this.n = n; } valueOf() { calls++; return this.n; } toString() { calls += 10; return "$" + this.n; } }
class Coin extends Money { toString() { return super.toString() + "c"; } }
class Plain { constructor(n) { this.n = n; } }
class Late { constructor(n) { this.n = n; } }
Late.prototype.toString = function () { calls += 100; return "late" + this.n; };
const odd = { valueOf() { return { not: "a value" }; }, toString() { calls += 1000; return 7; } };
const nothing = { valueOf: null, toString() { return "nothing"; } };
const things = [new Money(3), new Coin(4), new Plain(5), new Late(6), odd, nothing, [new Money(1), [new Coin(2), null], undefined], [], [[[new Late(1)]]], /x/g, new Error("bad"), () => 1, 5, "text", null, undefined, true];
const quiet = things.filter((x) => typeof x !== "function");
for (const x of quiet) say(x + "", `${x}`, String(x), x * 1, x < 5, x + x === x + "" + x);
say(calls); calls = 0;
const joined = quiet.join("|"); say(joined, calls); calls = 0;
const keys = {}; for (const x of quiet) keys[x] = (keys[x] ?? 0) + 1;
say(Object.keys(keys).join(), calls); calls = 0;
say(quiet.map((x) => x == "$3" || x == 3 || x == 7).join(), calls); calls = 0;
say([new Money(5), new Money(3), new Coin(20)].sort().join()); calls = 0;
say([new Money(5), new Money(3), new Coin(20)].sort((a, b) => a - b).join(), Math.max(...[new Money(5), 3].map((x) => x + 1)), calls > 7); calls = 0;

// ---- what a conversion changes is seen right after it
const state = { n: 0, text: "", list: [1] };
const pushy = { toString() { state.n++; state.text += "!"; state.list.push(state.n); return "p" + state.n; } };
function before(x) { const a = state.n, b = state.list.length, t = `${x}`; return [a, state.n, b, state.list.length, t, state.text].join(); }
say(before(pushy), before("s"), before([pushy, pushy]), before(1));
let total = 0;
const adds = { valueOf() { total += 5; return total; } };
function add(x, y) { const old = total; const z = x + y; return old + ":" + total + ":" + z; }
say(add(1, 2), add(adds, 1), add("a", adds), add(adds, adds), add([adds], 0));
function smaller(x, y) { const n = state.list.length; if (x < y) return n + "<" + state.list.length; return n + ">=" + state.list.length; }
say(smaller(1, 2), smaller(pushy, "q"), smaller("a", pushy), smaller([pushy], [pushy]));

// ---- things that hold themselves, and errors with odd names
const ring = [1, 2]; ring.push(ring, [ring, 3]); say(String(ring), ring + "", ring.join("-"));
const pair = [0]; const other = [pair]; pair[0] = other; say(String(pair) === "", pair + "x");
const strange = new Error("m"); strange.name = { toString: () => (state.n = 50, "Odd") }; strange.message = new Money(9);
say(String(strange), state.n, strange + "");
class Own extends Error { get name() { return "Own" + this.message.length; } } say(String(new Own("four")), new Own("") + "");
class Bare extends Error { toString() { return "bare " + this.message; } } say(`${new Bare("b")}`, [new Bare("in a list")] + "");

// ---- keys that are symbols
const mark = Symbol("mark");
const names = { toString() { return mark; } }, turns = { [Symbol.iterator]: 1, [mark]: "marked", x: "ex" };
say(turns[names], turns[{ toString: () => "x" }], turns[["x"]], turns[hide([mark])[0]], names in turns);
for (const k of [names, "x", { toString: () => "new" }]) { turns[k] = "set " + typeof k; say(turns[k], turns[mark], turns.x, turns.new); }
let thrown = []; for (const f of [() => names + "", () => `${names}`, () => names * 1, () => +mark, () => mark + "", () => ({}) + { valueOf: () => ({}), toString: () => ({}) }]) try { f(); thrown.push("none"); } catch (e) { thrown.push(e instanceof TypeError); }
say(thrown.join());

// ---- methods that come later, or throw, or are asked for by name
const grows = {}; say(grows + ""); grows.toString = () => "grown"; say(grows + "", [grows, grows] + ""); grows.valueOf = () => 12; say(grows + 1, `${grows}`, grows > 11); delete grows.toString; say(`${grows}`); delete grows.valueOf; say(grows + 1);
const fails = { toString() { throw new RangeError("no text"); } };
function risky(x) { let step = 1; try { step = 2; const t = "a" + x; step = 3; return t + step; } catch (e) { return e.name + step; } }
say(risky(fails), risky(1), risky([[fails]]), risky(new Late(1)), risky(pushy));
const table = {}; for (const [k, v] of [["toString", () => "by name"], ["valueOf", () => 8]]) { table[hide(k)] = v; say(table + "", `${table}`); }
class Counter { static #made = 0; #id = ++Counter.#made; toString() { return "#" + this.#id; } } say([new Counter, new Counter, new Counter].join(), `${new Counter}`);
say([1, [2, [3, [new Money(4)]]]].toString(), [[], [[]], [null], [undefined]].toString(), String([,]), String([1, , 2]));

// ---- variables read by a conversion before they have a value
const reads = { toString() { return "early " + early; } };
try { say("" + reads); } catch (e) { say(e instanceof ReferenceError); }
let early = "value"; say("" + reads, `${[reads]}`);
var hoisted = 5; const soon = { valueOf() { return hoisted; } }; function use() { return soon + 1; } say(use()); hoisted = 6; say(use(), Number(soon), Number([soon]), Number([]), Number([5]), -soon, +[7], ~soon, soon ** 2, soon % 4, `${Number(new Money(1))}`);
console.log(out.join("\n"));
