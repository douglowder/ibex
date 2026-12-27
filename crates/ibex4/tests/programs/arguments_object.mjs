// `arguments`
const out = [];
const say = (...a) => out.push(a.map(String).join(' '));
function count() { return arguments.length; }
function nth(n) { return arguments[n]; }
function sum(a, b) { let t = 0; for (let i = 0; i < arguments.length; i++) t += arguments[i]; return t; }
say(count(), count(1), count(1, undefined, 'x'), count(...[1, 2, 3]));
say(nth(0), nth(1), nth(1, 'one'), nth(7, 'one'), nth(-1), nth(1.5, 2, 3), nth(NaN));
say(sum(1, 2, 3, 4), sum(), sum.apply(null, [5, 6]), sum.call(null, 7, 8, 9));
// They don't follow the parameters.
function changed(a, b) { a = 'new'; b = 'also'; return [arguments[0], arguments[1], arguments.length, a, b].join(); }
say(changed('old'), changed(1, 2, 3));
// Passed on.
function join(...x) { return x.join('-') + (this?.end ?? ''); }
function pass() { return join(...arguments); }
function passSome() { return join('<', ...arguments, '>'); }
function apply() { return join.apply(this, arguments); }
function applyMaybe() { return this?.f?.apply(this, arguments); }
say(pass(), pass(1, 2), passSome('a'), apply.call({ end: '!' }, 1, 2, 3), applyMaybe(1), applyMaybe.call({ f: join, end: '?' }, 4, 5));
function list() { return [...arguments, 'end']; }
function from() { return Array.from(arguments); }
function mapped() { return Array.from(arguments, (x) => x * 2); }
say(list(1, 2).join(), from('a', 'b', 'c').length, mapped(1, 2, 3).join());
function each() { let s = ''; for (const x of arguments) s += `[${x}]`; return s; }
say(each(), each(1, 'two', null));
// Arrow functions share them.
function arrow() { const f = () => arguments[0], g = (a) => (() => arguments.length + a)(); return [f(5), f(), g(10)].join(); }
say(arrow('mine', 2), arrow());
const o = { m() { return arguments.length; }, get g() { return arguments.length; }, set s(v) { this.n = arguments.length + v; }, a() { return [1, 2].map(function () { return arguments.length; }).join(); } };
o.s = 5;
say(o.m(1, 2), o.g, o.n, o.a());
class C { constructor() { this.n = arguments.length; this.first = arguments[0]; } static make() { return new C(...arguments); } }
class D extends C { constructor() { super(...arguments); this.d = arguments.length; } }
class E extends C {}
say(new C(1, 2).n, C.make('x', 'y', 'z').n, new D(4, 5).first, new D(4, 5).d, new E(1, 2, 3).n);
function* gen() { yield arguments.length; yield arguments[1]; for (const x of arguments) yield x; }
say([...gen(1, 2)].join());
const waits = async function () { await null; return arguments.length + ':' + arguments[0]; };
function dflt(a = arguments.length, b = arguments[0]) { return a + '/' + b; }
say(dflt(), dflt(undefined, 2), dflt(9));
function kind() { return typeof arguments; }
say(kind(), [3, 1, 2].map(function (x) { return arguments.length + x; }).join());
function key(k) { return arguments[k === 'n' ? 1 : 0]; }
say(key('n', 'yes'), key('m'));
function opt() { return arguments[0]?.x; }
say(opt(), opt({ x: 3 }));
function rec(n) { return n ? rec.apply(null, [n - 1, ...arguments]) : arguments.length; }
say(rec(4));
try { say(arguments); } catch (e) { say(e.name, e.message); }
const top = () => { try { return arguments.length; } catch (e) { return e.message; } };
say(top(1), typeof arguments);
waits('w', 2).then((x) => { say(x); console.log(out.join('\n')); });
