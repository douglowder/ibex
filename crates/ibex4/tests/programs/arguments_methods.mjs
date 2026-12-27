// Methods of arrays that are called on `arguments`.
// Slice of arguments.
{
  function f() { return Array.prototype.slice.call(arguments, 1); } console.log(f(1, 2, 3), f(), f(1));
  function g(a) { var rest = [].slice.call(arguments); rest.shift(); return rest.concat(a); } console.log(g(1, "x", null));
}
// Slice in a variable.
{
  var slice = Array.prototype.slice; function h() { return slice.call(arguments, 0, 2); } console.log(h(1, 2, 3));
  const { slice: cut } = []; function i() { return cut.call(arguments, -1); } console.log(i(1, 2, 3));
}
// Others on arguments.
{
  function all() { return [Array.prototype.join.call(arguments, "-"), [].indexOf.call(arguments, 2), Array.prototype.includes.call(arguments, 9), Array.prototype.at.call(arguments, -1)]; } console.log(all(1, 2, 3));
  function sum() { return Array.prototype.reduce.call(arguments, function (a, b) { return a + b; }, 0); } console.log(sum(1, 2, 3), sum());
  function up() { return Array.prototype.map.call(arguments, (x, i) => x * i); } console.log(up(5, 6, 7));
  function each() { var out = []; Array.prototype.forEach.call(arguments, function (x) { out.push(x); }); return out; } console.log(each("a", "b"));
}
// Shift of arguments.
{
  function on() { var name = Array.prototype.shift.call(arguments); return [name, arguments.length, arguments[0]]; } console.log(on("click", 1, 2));
}
// Spread and arguments.
{
  function k(xs) { return Array.prototype.slice.call(arguments, ...[1, 2]); } console.log(k(1, 2, 3));
}
// Partial.
{
  function partial(fn) { var held = Array.prototype.slice.call(arguments, 1); return function () { return fn.apply(this, held.concat(Array.prototype.slice.call(arguments))); }; }
  console.log(partial(function (a, b, c) { return [a, b, c].join(); }, 1, 2)(3));
}
// Emitter.
{
  function Emitter() { this.h = {}; }
  Emitter.prototype.on = function (t, f) { (this.h[t] = this.h[t] || []).push(f); return this; };
  Emitter.prototype.emit = function (t) { var args = Array.prototype.slice.call(arguments, 1); (this.h[t] || []).forEach(function (f) { f.apply(this, args); }, this); };
  var e = new Emitter(); e.n = 1; e.on("a", function (x, y) { this.n += x * y; }); e.emit("a", 2, 3); e.emit("b"); console.log(e.n);
}
