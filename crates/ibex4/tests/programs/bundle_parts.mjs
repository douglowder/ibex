// The functions that bundlers add to programs, as older versions of Bun and esbuild write them.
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
var __commonJS = (cb, mod) => () => (mod || cb((mod = { exports: {} }).exports, mod), mod.exports);
var __returnValue = (v) => v;
function __exportSetter(name, newValue) {
  this[name] = __returnValue.bind(null, newValue);
}
var __export = (target, all) => {
  for (var name in all)
    __defProp(target, name, {
      get: all[name],
      enumerable: true,
      configurable: true,
      set: __exportSetter.bind(all, name)
    });
};
var __exportCjs = (target, getters, setters) => {
  for (var name in getters)
    __defProp(target, name, {
      get: getters[name],
      set: setters[name],
      enumerable: true,
      configurable: true
    });
};
var __export2 = (target, all) => {
  for (var name in all)
    __defProp(target, name, { get: all[name], enumerable: true });
};
var __esm = (fn, res) => () => (fn && (res = fn(fn = 0)), res);
var __require = /* @__PURE__ */ ((x) => typeof require !== "undefined" ? require : typeof Proxy !== "undefined" ? new Proxy(x, {
  get: (a, b) => (typeof require !== "undefined" ? require : a)[b]
}) : x)(function(x) {
  if (typeof require !== "undefined")
    return require.apply(this, arguments);
  throw Error('Dynamic require of "' + x + '" is not supported');
});

// A module that others can't load.
const missing = () => { try { return __require("fs"); } catch (e) { return e.message; } };
console.log(missing(), typeof require, typeof module, typeof exports);

// Getters whose setters do nothing, as `import * as x` gives them.
let count = 1;
const names = ["a", "b"];
var exports_counter = {};
__export(exports_counter, {
  count: () => count,
  names: () => names,
  "with-dash": () => dashed,
  default: () => Counter
});
var dashed = 1;
class Counter {
  static made = 0;
  constructor() { this.n = ++count; Counter.made++; }
}
exports_counter.count = 50;
console.log(exports_counter.count, exports_counter.names, exports_counter["with-dash"], new exports_counter.default().n, exports_counter.count, count);
console.log(Object.keys(exports_counter), { ...exports_counter }.count, "names" in exports_counter);
for (const k in exports_counter) console.log(k, typeof exports_counter[k]);

// Setters that change the variables.
let level = 0;
var exports_level = {};
__exportCjs(exports_level, { level: () => level, twice: () => twice }, { level: (n) => level = n, twice: (n) => twice = n });
function twice() { return level * 2; }
exports_level.level = 4;
console.log(level, exports_level.twice(), exports_level);

// Getters only, which nothing removes.
var exports_fixed = {};
__export2(exports_fixed, { level: () => level, up: () => up });
const up = () => ++level;
console.log(exports_fixed.up(), exports_fixed.level);
// And one that nobody asks for.
var exports_unused = {};
__export2(exports_unused, { up: () => up });

// Modules that aren't of the language, seen in both ways, more than once.
var require_plain = __commonJS(function(exports, module) {
  console.log("plain runs");
  exports.one = 1;
  exports.add = (a, b) => a + b;
  exports.list = [1, 2];
});
var require_marked = __commonJS(function(exports) {
  Object.defineProperty(exports, "__esModule", { value: true });
  exports.default = "its default";
  exports.other = { deep: true };
});
var require_function = __commonJS(function(exports, module) {
  module.exports = function area(w, h) { return w * h; };
  module.exports.unit = "cm";
});
var plain = __toESM(require_plain(), 1);
var plain2 = __toESM(require_plain());
var marked, marked2 = __toESM(require_marked());
marked = __toESM(require_marked(), 1);
var area = __toESM(require_function(), 1);
var area2 = __toESM(require_function(), 1);
console.log(plain.one, plain.add(1, 2), plain.missing, plain2.default === plain.default, plain2.default.list, plain2.one);
console.log(marked2.default, marked2.other, marked.default, marked.other === marked2.other);
console.log(area.default(2, 3), area.unit, area2.unit, area2.default === area.default, area2.missing);
plain.default.one = 7;
console.log(plain.one, plain2.one);

// Modules that run when something first asks for them.
var state, bump;
var init_state = __esm(() => {
  console.log("state runs");
  state = { on: false };
  bump = () => { state.on = !state.on; return state.on; };
});
var init_user = __esm(() => {
  init_state();
  console.log("user runs", state);
});
init_user();
init_state();
console.log(bump(), bump(), state);

// A function that makes others which keep its variables, called at the start of a statement, and one whose names mean
// something else where it's called.
const log = [];
const keeping = (start) => { let n = start; return { up: () => ++n, get now() { return n; } }; };
const first = keeping(10)
keeping(20)
{
  const log = "not this";
  const start = 3, noted = noting(start);
  console.log(noted(), noted(), log);
}
function noting(x) { const add = () => { log.push(x); return log.length; }; return add; }
console.log(first.up(), first.up(), first.now, log);
function nested() { const n = "outer"; const inner = keeping(1); return [inner.up(), n].join(); }
console.log(nested(), nested());
// A class in a function that is called twice, each time in a place that runs once.
function make(n) { class B { x = n; static all = [n]; } return new B(); }
const b1 = make(1), b2 = make(2);
console.log(b1.x, b2.x, b1.constructor === b2.constructor, b2.constructor.all, b1, b2 instanceof b1.constructor);
