// Programs that use something Ibex4 doesn't have. Each has to be refused, while it's compiled or when it runs, with the
// message that its first line gives. None may go on with a wrong value.
// ---- a BigInt isn't supported yet
console.log(12n);
// ---- the global `SharedArrayBuffer` isn't supported yet
console.log(new SharedArrayBuffer({}).deref());
// ---- a class that isn't at the top level of the program isn't supported yet
function make(n) { class B { x = n; } return new B(); } for (const n of [1, 2]) console.log(make(n).x);
// ---- `bind` on something other than a function isn't supported yet
class A { constructor(x) { this.x = x; } } try { console.log(new (A.bind(null, 1))().x); } catch (e) { console.log(e.name); }
// ---- a function that looks at `this`, called on what a module exports, isn't supported yet
var __create = Object.create;
var __getProtoOf = Object.getPrototypeOf;
var __defProp = Object.defineProperty;
var __getOwnPropNames = Object.getOwnPropertyNames;
var __hasOwnProp = Object.prototype.hasOwnProperty;
function __accessProp(key) {
  return this[key];
}
var __toESMCache_node;
var __toESMCache_esm;
var __toESM = (mod, isNodeMode, target) => {
  var canCache = mod != null && typeof mod === "object";
  if (canCache) {
    var cache = isNodeMode ? __toESMCache_node ??= new WeakMap : __toESMCache_esm ??= new WeakMap;
    var cached = cache.get(mod);
    if (cached)
      return cached;
  }
  target = mod != null ? __create(__getProtoOf(mod)) : {};
  const to = isNodeMode || !mod || !mod.__esModule || !__hasOwnProp.call(mod, "default") ? __defProp(target, "default", { value: mod, enumerable: true }) : target;
  if (mod && typeof mod === "object" || typeof mod === "function") {
    for (let key of __getOwnPropNames(mod))
      if (!__hasOwnProp.call(to, key))
        __defProp(to, key, {
          get: __accessProp.bind(mod, key),
          enumerable: true
        });
  }
  if (canCache)
    cache.set(mod, to);
  return to;
};
var module = { name: "m", who() { return this.name; } }, x = __toESM(module); console.log(x.who());
// ---- `yield*` in an async generator isn't supported yet
async function* all() { yield* [1, 2]; } try { for await (const x of all()) console.log(x); } catch (e) { console.log(e.name); }
// ---- waiting for an object with a method called `then` isn't supported yet
const hide = (x) => (Date.now() > 0 ? x : [x].join()); const t = {}; for (const n of ["b", "then"]) t[hide(n + "")] = (f) => f(1); t[[..."neht"].reverse().join("")] = (f) => f(1); try { console.log(await t); } catch (e) { console.log(e.name); }
// ---- a `Proxy` whose handler has `ownKeys` isn't supported yet
const p = new Proxy({ a: 1 }, { ownKeys: () => ['b'] }); console.log(Object.keys(p));
// ---- a `Proxy` for this kind of object isn't supported yet
const p = new Proxy([1, 2], {}); console.log(p.length);
// ---- a `Proxy` for this kind of object isn't supported yet
const p = new Proxy((x) => x, {}); console.log(p(1));
// ---- a `Proxy` for this kind of object isn't supported yet
const p = new Proxy({ a: 1 }, { get: () => 2 }), q = new Proxy(p, {}); console.log(q.a);
// ---- a `Proxy` for this kind of object isn't supported yet
const p = new Proxy(class A { static x = 1; }, {}); console.log(p.x, new p());
// ---- `Proxy.revocable` isn't supported yet
const { proxy, revoke } = Proxy.revocable({ a: 1 }, {}); revoke(); try { console.log(proxy.a); } catch (e) { console.log(e.name); }
// ---- a `Proxy` for an object with properties that may not change isn't supported yet
const p = new Proxy(Object.freeze({ a: 1 }), { get: () => 2 }); try { console.log(p.a); } catch (e) { console.log(e.name); }
// ---- a getter or a setter of an object behind a `Proxy` without `get` or `set` isn't supported yet
const p = new Proxy({ a: 1, get b() { return this; } }, {}); console.log(p.b === p);
// ---- what the program does with a `Proxy` here isn't supported yet
const p = new Proxy({ a: 1 }, { get: () => 2 }); console.log({ ...p });
// ---- what the program does with a `Proxy` here isn't supported yet
const p = new Proxy({ a: 1 }, { get: () => 2 }); console.log(JSON.stringify(p));
// ---- what the program does with a `Proxy` here isn't supported yet
const p = new Proxy({ a: 1 }, { get: (t, k) => t[k] }); console.log(`${p}`);
// ---- what the program does with a `Proxy` here isn't supported yet
const p = new Proxy({ a: 1 }, { get: (t, k) => t[k] }); try { for (const x of p) console.log(x); } catch (e) { console.log(e.name); }
// ---- what the program does with a `Proxy` here isn't supported yet
const p = new Proxy({ a: 1 }, { get: (t, k) => k === 'z' ? 26 : t[k] }), c = Object.create(p); console.log(c.a, c.z);
// ---- what the program does with a `Proxy` here isn't supported yet
const p = new Proxy({ a: 1 }, { get: () => 2 }); console.log(JSON.stringify([1, p]));
// ---- what the program does with a `Proxy` here isn't supported yet
const p = new Proxy({ a: 1 }, { get: () => 2 }), list = [1, p]; console.log(`${list}`);
// ---- what the program does with a `Proxy` here isn't supported yet
const p = new Proxy({ a: 1 }, { get: () => 2 }); try { console.log(structuredClone([1, p])); } catch (e) { console.log(e.name); }
// ---- `Proxy` isn't supported yet
try { console.log(Proxy({}, {})); } catch (e) { console.log(e.name, e.message); }
// ---- `__proto__` in an object literal after a getter or a setter isn't supported yet
const up = { u: 1 }; console.log({ get a() { return 1; }, __proto__: up }.u);
// ---- `localeCompare` with a list of languages isn't supported yet
console.log('a'.localeCompare('b', ['de', 'en']));
// ---- `localeCompare` with `usage: "search"` isn't supported yet
const how = { usage: 'search' }; try { console.log('a'.localeCompare('b', 'de', how)); } catch (e) { console.log(e.name); }
// ---- `localeCompare` with a `collation` isn't supported yet
try { console.log('a'.localeCompare('b', 'de', JSON.parse('{"collation":"phonebk"}'))); } catch (e) { console.log(e.name); }
// ---- `localeCompare` with a language that says how to compare isn't supported yet
try { console.log('a'.localeCompare('b', ['de-u-co-phonebk', 'en'].at(0))); } catch (e) { console.log(e.name); }
// ---- an array method called on something that isn't an array isn't supported yet
for (const x of ['abc', { length: 1, 0: 'a' }]) try { console.log([].map.call(x, (y) => y)); } catch (e) { console.log(e.name); }
// ---- turning a function into text isn't supported yet
const f = (x) => x; try { console.log(`${[f, 1][0]}`); } catch (e) { console.log(e.name); }
// ---- cloning an object of a class isn't supported yet
class P { x = 1; } try { console.log(structuredClone([new P(), 1][0])); } catch (e) { console.log(e.name); }
// ---- reading a built-in method under a name computed at run time isn't supported yet
const o = [1]; let k = 'con'; for (const c of 'cat') k += c; try { console.log(o[k]); } catch (e) { console.log(e.name); }
// ---- `map` over elements that were never set, as in `new Array(3).map(f)`, isn't supported yet
function g(a) { return a.map((x) => x + 1); } const l = [1, 2, 3]; console.log(g(l)); l.length = 5; try { console.log(g(l)); } catch (e) { console.log(e.name); }
// ---- a callback that changes the length of the array it's called for isn't supported yet
const q = [3, 1, 2, 5]; try { console.log(q.findLast((x) => { q.pop(); q.pop(); return x > 9; })); } catch (e) { console.log(e.name); }
// ---- an object around a primitive value isn't supported yet
for (const x of ['ab', { a: 1 }]) try { console.log(Object.assign(x, { b: 1 })); } catch (e) { console.log(e.name); }
// ---- freezing a regular expression that remembers a position isn't supported yet
const freeze = (x) => Object.freeze(x); try { console.log(freeze(/a/g), freeze([1])); } catch (e) { console.log(e.name); }
// ---- `arguments` as a value isn't supported yet
function f() { return arguments; } console.log(f(1).length);
// ---- a key of `arguments` that isn't a number isn't supported yet
function f(k) { return arguments[k]; } console.log(f('length'));
// ---- calling an element of `arguments` isn't supported yet
function f() { return arguments[0](); } console.log(f(function () { return typeof this; }));
// ---- `arguments` next to a rest parameter isn't supported yet
function f(...a) { return arguments.length + a.length; } console.log(f(1));
// ---- a `var` that repeats a parameter which the default value of another one uses in a function isn't supported yet
function f(p, q = () => p) { p = 'changed'; const x = q(); var p; return x + p; } console.log(f('given'));
// ---- a class with several possible parents isn't supported yet
class A { static x = 1; } class B { static x = 2; } const all = [A, B]; for (const P of all) { class C extends P {} console.log(C.x); }
// ---- 1:1: changing what a built-in class has for its instances isn't supported yet
Array.prototype.last = function () { return this[this.length - 1]; }; console.log([1, 2].last());
// ---- ibex4: changing what a built-in class has for its instances isn't supported yet
for (const x of [Array.prototype, { a: 1 }]) x.b = 2; console.log([].b);
// ---- Uncaught TypeError: Cannot read properties of null (reading 'x')
null.x;
// ---- Uncaught 5
await null; throw 5;
// ---- Uncaught Error: later
setTimeout(() => console.log('never'), 50); Promise.reject(new Error('later'));
// ---- something else under `size` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"size":"1"}');
// ---- something else under `label` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"label":1}');
// ---- something else under `size` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"size":{}}');
// ---- something else under `size` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"size":[]}');
// ---- something else under `at` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"at":[1,2]}');
// ---- something else under `at` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"at":"1,2"}');
// ---- something else under `x` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"at":{"x":"1"}}');
// ---- something else under `z` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"at":{"x":1,"z":{}}}');
// ---- something else under `tags` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"tags":{}}');
// ---- something else under `tags` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"tags":["a",1]}');
// ---- something else under `tags` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
console.log(new Box(structuredClone(JSON.parse('{"tags":["a",1]}'))));
// ---- something else under `x` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
console.log(new Box(structuredClone(JSON.parse('{"at":{"x":"1"}}'))));
// ---- something else under `tags` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"tags":["a",["a"]]}');
// ---- something else under `parts` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"parts":["a"]}');
// ---- something else under `id` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"parts":[{"id":1},{"id":null}]}');
// ---- something else under `extra` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"extra":{}}');
// ---- something else under `extra` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"extra":[]}');
// ---- something else under `kind` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"kind":"bag"}');
// ---- something else under `name` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"name":"x"}');
// ---- something else under `toString` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"toString":1}');
// ---- something else under `1` than the program itself puts there
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; this.kind = "box"; } name() { return "box"; } }
const own = new Box({ size: 1, label: "a", at: { x: 1, y: 2 }, tags: ["a"], parts: [{ id: 1 }], on: true });
const show = (text) => { const b = new Box(JSON.parse(text)); console.log(b.size, b.label, b.at, b.tags, b.parts, b.kind); return b; };
console.log(own, own.name(), show('{"size":2,"label":"b","at":{"x":3,"z":"new"},"tags":["b","c"],"parts":[{"id":2,"more":null}],"on":false,"extra":5,"kind":"box"}').extra);
show('{"1":1}');
// ---- putting a part of parsed JSON into another
// with: --adopt
class Box { constructor(from) { for (const name in from) this[name] = from[name]; } }
const own = new Box({ at: { x: 1 }, to: { x: 2 } });
const from = JSON.parse('{"at":{"x":3},"to":{"x":4}}'); from.to = 5; from.at = { x: 6 };
const b = new Box(from); console.log(own, b.at.x, b.to);
const more = JSON.parse('{"at":{"x":3},"to":{"x":4}}'); more.to = more.at; console.log(new Box(more).to.x);
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); console.log(Object.keys(s));
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); console.log(s[0]);
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); const i = [1, 2, 0].at(-1); console.log(s[i]);
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); console.log({ ...s });
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); for (const k in s) console.log(k);
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); console.log(0 in s);
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); console.log(Object.hasOwn(s, "length"), s.hasOwnProperty("0"));
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); console.log(Object.entries(s), Object.values(s));
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); console.log(Object.assign({}, s));
// ---- the characters or the length of an object that `new String` made as its properties
const all = [["a", "b"], new String([1, 2].join())]; for (const x of all) console.log(x[0]);
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); try { s[0] = "x"; } catch (e) { console.log(e.name); } console.log(s + "");
// ---- cloning an object of a class
const s = new String([1, 2].join()); console.log(structuredClone(s));
// ---- the characters or the length of an object that `new String` made as its properties
const s = new String([1, 2].join()); const { length, 0: first } = s; console.log(length, first);
// ---- `JSON.parse` with a function that uses `this` or a third argument
console.log(JSON.parse("[1]", function (k, v) { return this === undefined ? k : v; }));
// ---- `JSON.parse` with a function that uses `this` or a third argument
console.log(JSON.parse("[1]", (k, v, about) => about.source ?? v));
// ---- `arguments` as a value
function f() { return Array.prototype.reverse.call(arguments); } console.log(f(1, 2));
// ---- `arguments` as a value
function f() { return Array.prototype.map.call(arguments, (x, i, all) => Array.isArray(all)); } console.log(f(1, 2));
// ---- `arguments` as a value
const first = (xs) => xs[0], take = [first, Array.prototype.slice][[1, 2].indexOf(1)]; function f() { return take.call(arguments, 0); } console.log(f(1, 2));
