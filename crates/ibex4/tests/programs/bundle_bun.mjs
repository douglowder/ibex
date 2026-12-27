// What Bun 1.5 makes of eight small modules, two of them of the language and lazily run, and the others CommonJS.
var __create = Object.create;
var __getProtoOf = Object.getPrototypeOf;
var __defProp = Object.defineProperty;
var __getOwnPropNames = Object.getOwnPropertyNames;
var __getOwnPropDesc = Object.getOwnPropertyDescriptor;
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
var __toCommonJS = (from) => {
  var entry = (__moduleCache ??= new WeakMap).get(from), desc;
  if (entry)
    return entry;
  entry = __defProp({}, "__esModule", { value: true });
  if (from && typeof from === "object" || typeof from === "function") {
    for (var key of __getOwnPropNames(from))
      if (!__hasOwnProp.call(entry, key))
        __defProp(entry, key, {
          get: __accessProp.bind(from, key),
          enumerable: !(desc = __getOwnPropDesc(from, key)) || desc.enumerable
        });
  }
  __moduleCache.set(from, entry);
  return entry;
};
var __moduleCache;
var __commonJS = (cb, mod) => () => (mod || cb((mod = { exports: {} }).exports, mod), mod.exports);
var __export = (target, all) => {
  for (var name in all)
    __defProp(target, name, {
      get: all[name],
      enumerable: true,
      configurable: true
    });
};
var __esm = (fn, res, err) => () => {
  if (fn)
    try {
      res = fn(fn = 0);
    } catch (e) {
      err = [e];
    }
  if (err)
    throw err[0];
  return res;
};
var __require = /* @__PURE__ */ ((x) => typeof require !== "undefined" ? require : typeof Proxy !== "undefined" ? new Proxy(x, {
  get: (a, b) => (typeof require !== "undefined" ? require : a)[b]
}) : x)(function(x) {
  if (typeof require !== "undefined")
    return require.apply(this, arguments);
  throw Error('Dynamic require of "' + x + '" is not supported');
});

// counter.cjs
var require_counter = __commonJS(function(exports) {
  var n = 0;
  exports.next = () => ++n;
  exports.label = "counter";
  exports.own = function() {
    return typeof this;
  };
  exports.late = undefined;
  exports.setLate = (x) => {
    exports.late = x;
  };
});

// fn.cjs
var require_fn = __commonJS(function(exports, module) {
  function make(a) {
    return `made ${a}`;
  }
  make.version = "1.2";
  make.default = "the default of a function";
  module.exports = make;
});

// es.cjs
var require_es = __commonJS(function(exports) {
  Object.defineProperty(exports, "__esModule", { value: true });
  exports.default = function hello(x) {
    return "hello " + x;
  };
  exports.named = [1, 2, 3];

  class Shape {
    constructor(n) {
      this.n = n;
    }
    area() {
      return this.n * this.n;
    }
  }
  exports.Shape = Shape;
});

// uses.cjs
var require_uses = __commonJS(function(exports, module) {
  var c = require_counter();
  var f = require_fn();
  var { Shape } = require_es();

  class Box extends Shape {
    constructor(n) {
      super(n);
      this.c = c.next();
    }
    volume() {
      return this.area() * this.n;
    }
  }
  module.exports = { Box, twice: (x) => f(f(x)), label: c.label };
});

// lazy.mjs
var exports_lazy = {};
__export(exports_lazy, {
  count: () => count,
  default: () => Lazy,
  list: () => list,
  up: () => up
});
function up() {
  count++;
  return count;
}

class Lazy {
  constructor() {
    this.at = up();
  }
}
var count = 0, list;
var init_lazy = __esm(() => {
  console.log("lazy runs");
  list = ["a", "b"];
});

// math.mjs
var exports_math = {};
__export(exports_math, {
  add: () => add,
  default: () => math_default,
  grow: () => grow,
  total: () => total
});

// main.mjs
var counter2 = __toESM(require_counter(), 1);
var import_counter = __toESM(require_counter(), 1);
var import_fn2 = __toESM(require_fn(), 1);
var all = __toESM(require_fn(), 1);
var es = __toESM(require_es(), 1);
var import_es2 = __toESM(require_es(), 1);
var import_uses = __toESM(require_uses(), 1);

// needs.cjs
var seen = 0;
var $get = () => {
  seen++;
  const l = (init_lazy(), __toCommonJS(exports_lazy));
  return [l.count, l.list.length, seen, Object.keys(l).join()];
};
var $up = () => (init_lazy(), __toCommonJS(exports_lazy)).up();
var $make = () => new ((init_lazy(), __toCommonJS(exports_lazy))).default().at;
var $missing = () => {
  try {
    return (()=>{throw new Error("Cannot require module "+"not-there");})();
  } catch (e) {
    return e.message;
  }
};

// other.mjs
var counter = __toESM(require_counter(), 1);
var import_fn = __toESM(require_fn(), 1);
var import_es = __toESM(require_es(), 1);
var report = () => [counter.label, import_fn.default("x"), import_fn.version, typeof import_es.default, import_es.named.length, new import_es.Shape(3).area()].join(" ");

// math.mjs
var add = (a, b) => a + b;
var total = 5;
function grow() {
  total += 1;
  return total;
}
function math_default() {
  return "nameless";
}

// main.mjs
console.log(counter2.next(), import_counter.default.next(), counter2.label, counter2.missing);
console.log(import_fn2.default("a"), import_fn2.version, all.version);
console.log(es.named, typeof es.default, import_es2.default, new es.Shape(4).area());
console.log(new import_uses.default.Box(3).volume(), new import_uses.default.Box(2).c, import_uses.default.twice("b"), import_uses.default.label);
console.log($get(), $up(), $up(), $make(), $get(), $missing());
console.log(report());
console.log(Object.keys(exports_math), add(1, 2), exports_math);
for (const [k, f] of Object.entries(exports_math))
  console.log(k, typeof f);
