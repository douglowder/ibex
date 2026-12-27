// Methods of built-in classes, taken from their prototypes and called on something.
const any = (x) => [x][Math.random() < 2 ? 0 : 1];
const some = (x) => [x][Math.random() < 2 ? 0 : 1];
const say = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ": " + e.message); } };
const tag = Object.prototype.toString, own = Object.prototype.hasOwnProperty;
class P { constructor() { this.a = 1; } toString() { return "P!"; } }
class E extends TypeError { constructor(m) { super(m); this.name = "E"; } }
class T { get [Symbol.toStringTag]() { return "Tee"; } }
class N { get [Symbol.toStringTag]() { return 5; } }
const values = [1, "a", true, null, undefined, {}, [], [1, 2], () => 1, class {}, /x/g, new Error("m"), new RangeError("r"), new E("e"), new P(), new T(), new N(),
  new Map(), new Set(), Symbol("s"), Object.create(null), new Uint8Array(2), new Float64Array(1), Promise.resolve(), [1].values(), new Map().keys(), Math.max, Array, async () => 1, function* () {}];
for (const v of values) console.log(tag.call(v), Object.prototype.toString.call(any(v)), tag.apply(v));
for (const v of values) say(() => own.call(v, "a"));
for (const v of values) say(() => own.call(any(v), any("length")));
say(() => Object.prototype.toString.call(any([])).slice(8, -1));
say(() => Object.prototype.toString.call({}).replace(/^\[object /, "").replace(/]$/, ""));
// Each class has its own.
const same = (a, b) => console.log(a === b);
same([].toString, Object.prototype.toString); same([].toString, Array.prototype.toString); same(({}).toString, Object.prototype.toString);
same(new Error("a").toString, Error.prototype.toString); same(new E("a").toString, Error.prototype.toString); same(new Error("a").toString, Object.prototype.toString);
same((() => 1).toString, Function.prototype.toString); same("a".toString, String.prototype.toString); same((1).toString, Number.prototype.toString);
same(true.toString, Boolean.prototype.toString); same(/a/.toString, RegExp.prototype.toString); same(new Map().toString, Object.prototype.toString);
same(new Uint8Array(1).toString, Array.prototype.toString); same(new Map().get, Map.prototype.get); same([].map, Array.prototype.map); same(Array.prototype.map, Array.prototype.filter);
same("".at, Array.prototype.at); same(new Uint8Array(1).map, Uint8Array.prototype.map); same(any([]).toString, any({}).toString); same("a".valueOf, String.prototype.valueOf);
same([].valueOf, Object.prototype.valueOf); same(true.valueOf, Object.prototype.valueOf); same([][Symbol.iterator], Array.prototype[Symbol.iterator]); same(Array.prototype.values, Array.prototype[Symbol.iterator]);
same(Array.prototype.constructor, Array); same(Object.prototype.constructor, Object); same(TypeError.prototype.constructor, TypeError); same(Uint8Array.prototype.constructor, Uint8Array);
console.log(typeof Array.prototype.map, typeof Array.prototype.nothing, Array.prototype.nothing, String.prototype.replaceAll ? "has" : "lacks", Array.prototype.findLast ?? "none", "x");
// The text of each through a value that can be several.
for (const v of [1, "a", true, [1, [2, 3]], { a: 1 }, new Error("m"), new E("e"), /a+/gi, new P(), new T(), new Map(), new Set([1]), new Uint8Array(3), Promise.resolve(1), Symbol("q")]) console.log(v.toString(), any(v).toString());
for (const v of [1, "a", true, "b"]) console.log(v.valueOf(), any(v).valueOf());
say(() => null.toString()); say(() => any(undefined).toString());
say(() => String.prototype.toString.call(any(1))); say(() => Boolean.prototype.toString.call(any(1))); say(() => Boolean.prototype.valueOf.call(any("a"))); say(() => String.prototype.valueOf.call(any({})));
say(() => Object.prototype.valueOf.call(null)); say(() => Object.prototype.hasOwnProperty.call(null, "a")); say(() => Object.prototype.hasOwnProperty.call(any(undefined), any("b")));
say(() => Function.prototype.toString.call(any({})));
// On things that are like arrays, texts and so on.
say(() => Array.prototype.slice.call(some([1, 2, 3]), 1).join()); say(() => Array.prototype.map.call([1, 2], (x) => x + 1).join()); say(() => Array.prototype.join.call(some([1, 2]), "-"));
say(() => Array.prototype.concat.apply([], [[1], [2, 3], 4]).join()); say(() => Array.prototype.push.apply(some([1]), [2, 3])); say(() => String.prototype.trim.call(" a "));
say(() => String.prototype.slice.call("abc", 1)); say(() => Uint8Array.prototype.slice.call(new Uint8Array([1, 2, 3]), 1).join()); say(() => Array.prototype.some.call([1, 2], (x) => x > 1));
say(() => Map.prototype.get.call(new Map([[1, 2]]), 1)); say(() => Number.prototype.toFixed.call(1.25, 1)); say(() => Array.prototype.indexOf.call([1, 2], 2));
say(() => RegExp.prototype.test.call(/a/, "cat")); say(() => Function.prototype.call.call((a) => a, null, 7)); say(() => Function.prototype.apply.call((a, b) => a + b, null, [7, 8]));
// Many calls of one with different things.
let n = 0; const keys = ["a", "b", "c", "toString"], o = { a: 1, c: undefined }, bare = Object.assign(Object.create(null), { b: 2 });
for (let i = 0; i < 4000; i++) for (const x of [o, bare]) n += Object.prototype.hasOwnProperty.call(x, keys[i & 3]) ? 1 : 0;
console.log(n);
const get = (object, property) => Object.prototype.hasOwnProperty.call(object, property) ? object[property] : undefined;
console.log(get(o, "a"), get(o, "toString"), get(bare, "b"), get(bare, "a"), get([5], 0), get("xy", "length"), get("xy", 1), get("xy", 2));
