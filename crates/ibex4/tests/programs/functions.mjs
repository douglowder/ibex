// What functions are called, how many arguments they expect, and how they look.
const a = () => {};
let b = function () {};
const c = function inner(x, y) {};
function d(x, y = 1, z) {}
async function e(x) {}
function* f(x, y, ...z) {}
const g = async (x) => x;
let h;
h = () => {};
let i;
i ??= (x, y) => {};
class J {
  constructor(p, q) {}
  field = () => 1;
  method(x) {}
  static make(x, y) {}
  static async later() {}
  *each() {}
}
class K extends J {}
const L = class {};
const M = class Inner extends K {
  constructor(only) {
    super(only, 1);
  }
};
const o = { a: () => {}, b() {}, c: function () {}, d: function named() {}, 'e f': () => {}, 1: () => {}, async g() {}, *h() {} };
const { p = () => {}, q: [r = function () {}] } = { q: [] };
for (const x of [a, b, c, d, e, f, g, h, i, J, K, L, M, new J().field, new J().method, J.make, J.later, new J().each]) console.log(x.name, x.length, x);
for (const x of Object.values(o)) console.log(JSON.stringify(x.name), x.length, x);
console.log(p.name, r.name, ((x) => x).name === '', (() => {}).length, o);
o.a.b = () => {};
console.log(o.a.b.name === '', o.a);
function counter() {}
counter.count = 5;
counter.next = { deep: { deeper: { a, b: counter } } };
console.log(counter, [a, [b, [c, [d, [J]]]]]);
class S {
  static make() {
    return new S();
  }
}
console.log([J, K, S], { J });
const list = [a, d, J];
let sum = 0;
let names = '';
for (let n = 0; n < 9; n++) {
  sum += list[n % 3].length;
  names += list[n % 3].name;
}
console.log(sum, names, typeof a.name, typeof a.length, 'name' in a, a.hasOwnProperty('length'), Object.keys(a), JSON.stringify({ a, x: [a] }));
console.log(Math.max.name, [].map.name, Math.max, [1].push, console.log.name);
try {
  a.name = 'other';
} catch (err) {
  console.log(err.name, a.name);
}
function defaults({ x } = {}, y) {}
function rest(...all) {}
function pattern([x], { y }) {}
console.log(defaults.length, rest.length, pattern.length);
const either = (n) => (n > 1 ? [1, 2, 3] : n > 0 ? 'text' : (x, y) => x);
console.log([0, 1, 2].map((n) => either(n).length));
