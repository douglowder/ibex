// What the instances of built-in classes inherit from, as values.
const tell = (f) => { try { return f(); } catch (e) { return e.name + ": " + e.message; } };
const O = Object.prototype, A = Array.prototype, F = Function.prototype, B = ArrayBuffer.prototype;
const has = O.hasOwnProperty;
console.log(has.call(B, "detached"), has.call(B, "nothing"), has.call(A, "push"), has.call(A, "length"), has.call(O, "push"), has.call(Uint8Array.prototype, "fill"), has.call(Uint8Array.prototype, "constructor"), has.call(TypeError.prototype, "toString"), has.call(F, "call"));
console.log("push" in A, "toString" in A, "nope" in A, "fill" in Uint8Array.prototype, "call" in F, "hasOwnProperty" in B);
console.log(typeof O, typeof A, typeof F, typeof Map.prototype, !!A, F(), F.name === "", F.length, A.length);
console.log(A.push === [].push, O.toString === {}.toString, A.constructor === Array, B.constructor === ArrayBuffer, F.constructor === Function, O.constructor === Object);
console.log(Error.prototype.name, TypeError.prototype.name, Error.prototype.message === "", RangeError.prototype.constructor === RangeError, Uint8Array.prototype.BYTES_PER_ELEMENT);
// The same through values that can be several things.
const pick = (list, i) => list[i % list.length];
for (let i = 0; i < 6; i++) {
  const p = pick([O, A, F, Map.prototype, Error.prototype, { push: 1 }], i);
  console.log(i, typeof p, typeof p.push, typeof p.get, has.call(p, "push"), has.call(p, "constructor"), p === O, p === A, "toString" in p, Object.keys(p).length, typeof p.toString);
}
// `Object.getPrototypeOf`.
class Base { m() { return 1; } }
class Sub extends Base { }
class Mine extends TypeError { }
function Old() { this.x = 1; }
Old.prototype.y = 2;
const up = Object.getPrototypeOf;
const things = [{}, [], new Map(), new Set(), /x/, () => 1, function () {}, new Base(), new Sub(), Base, Sub, Mine, new Mine("m"), new Error("e"), new RangeError("r"), new Uint8Array(2), new ArrayBuffer(3), Promise.resolve(1), new Old(), Old, Map, TypeError, "text", 5, true, Symbol("s"), Object.create(null), Object.create({ z: 1 }), Base.prototype, Sub.prototype, Mine.prototype, Old.prototype, O, A, F, Error.prototype, TypeError.prototype, Object.create(O)];
const known = [O, A, F, Map.prototype, Set.prototype, RegExp.prototype, Base.prototype, Sub.prototype, Mine.prototype, Base, Error.prototype, TypeError.prototype, RangeError.prototype, Uint8Array.prototype, B, Promise.prototype, Old.prototype, Error, TypeError, String.prototype, Number.prototype, Boolean.prototype, Symbol.prototype, null];
console.log(things.map((x) => known.indexOf(up(x))).join());
console.log(tell(() => up(null)), "|", tell(() => up(undefined)), "|", tell(() => up()));
const chain = (x) => { let n = 0; for (let p = up(x); p !== null; p = up(p)) n++; return n; };
console.log(things.filter((x) => !ArrayBuffer.isView(x)).map(chain).join());
// Is it a plain object?
const plain = (x) => { if (typeof x !== "object" || x === null) return false; const p = up(x); return p === null || p === Object.prototype; };
console.log(things.map((x) => +plain(x)).join(""));
console.log(up({ a: 1 }).a, up(Object.create({ z: 1 })).z, up(new Sub()).constructor.name, up(up(new Sub())).constructor.name, up(new Old()).y);
// `isPrototypeOf` and `propertyIsEnumerable`.
console.log(O.isPrototypeOf({}), O.isPrototypeOf(O), O.isPrototypeOf(Object.create(null)), A.isPrototypeOf([]), A.isPrototypeOf({}), Base.prototype.isPrototypeOf(new Sub()), Sub.prototype.isPrototypeOf(new Base()), Base.isPrototypeOf(Sub), O.isPrototypeOf(5), Error.prototype.isPrototypeOf(new Mine("x")), Error.isPrototypeOf(Mine));
const e = O.propertyIsEnumerable, d = { a: 1 }; Object.defineProperty(d, "h", { value: 1 });
console.log(e.call(d, "a"), e.call(d, "h"), e.call(d, "b"), e.call([1], 0), e.call([1], 1), e.call([1], "length"), e.call("ab", 1), e.call("ab", 2), e.call(Base, "prototype"), e.call(A, "push"), e.call(new Old(), "y"), e.call(new Old(), "x"));
// Inheriting from what every object has.
const o = Object.create(Object.prototype); o.a = 1; console.log(o, o.toString === O.toString, up(o) === O);
function Bare() { this.b = 1; } Bare.prototype = Object.prototype; console.log(new Bare().b, up(new Bare()) === O, new Bare() instanceof Object, new Bare() instanceof Bare);
// Shown and turned into text.
console.log(O, A, Map.prototype, RegExp.prototype, [Set.prototype, { a: A }], Number.prototype, B, Uint8Array.prototype, F);
console.log(String(O), `${A}|`, String(Map.prototype), String(Error.prototype), String(RegExp.prototype), JSON.stringify([O, A, Map.prototype, F, { a: Number.prototype }]));
console.log(O.toString.call(A), O.toString.call(O), O.toString.call(Map.prototype), O.toString.call(Error.prototype), O.toString.call(F));
console.log(O instanceof Object, A instanceof Object, A instanceof Array, TypeError.prototype instanceof Error, Error.prototype instanceof Error, F instanceof Function, F instanceof Object);
console.log(Array.isArray(A), Array.isArray(O), [O, A, []].map(Array.isArray).join(), Object.assign({ q: 1 }, A, O), { ...A }, Object.keys(A), Object.values(O));
for (const k in A) console.log("listed", k);
const m = new Map([[A, "a"], [O, "o"]]); console.log(m.get(Array.prototype), m.get(Object.prototype), m.has(F));
console.log(O.hasOwnProperty("toString"), O.toString(), F.call(null), F.toString === O.toString);
