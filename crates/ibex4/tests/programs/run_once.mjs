// Functions that run at most once, and some that only look like it.
const out = [];
const say = (...a) => out.push(a.map(String).join(' '));
const tryIt = (name, f) => { try { say(name, f()); } catch (e) { say(name, e.name, e.message); } };

// Called where they're written, in several ways.
const counter = (function () {
  let n = 0;
  var step = 1;
  function add(k) { n += k * step; return n; }
  return { add, faster() { step *= 2; }, get n() { return n; } };
})();
counter.add(2); counter.faster(); counter.add(3);
say('counter', counter.n, counter.add(1));
(() => { let hidden = 5; counter.show = () => hidden++; })();
say(counter.show(), counter.show());
(function (a, b = () => a) { a += 1; counter.b = b; counter.a = () => a; }).call(null, 7);
say(counter.a(), counter.b());
(function (a, b) { counter.c = () => a + b; b = 'B'; }).apply(null, ['A', 'b']);
say(counter.c());
!function () { var x = 1; counter.d = () => x++; }();
say(counter.d(), counter.d());

// In a loop, each turn has its own variables.
const each = [];
for (let i = 0; i < 3; i++) (function () { let n = i * 10; each.push(() => n++); })();
say(each.map((f) => f()).join(), each.map((f) => f()).join());

// Called twice, or by two names.
function made() { let n = 0; return () => ++n; }
const m1 = made(), m2 = made();
m1(); m1();
say(m1(), m2());
const again = () => { let n = 100; return () => ++n; };
const alias = again, k1 = again(), k2 = alias();
k1();
say(k1(), k2());

// Given to something that calls it more than once, or keeps it.
const twice = (f) => [f(1), f(2)];
const [t1, t2] = twice((x) => { let n = x; return () => n++; });
t1(); t1();
say(t1(), t2());
const kept = [];
const keep = (f) => { kept.push(f); return f(); };
const p1 = keep(() => { let n = 0; return () => ++n; }), p2 = kept[0]();
p1(); p1();
say(p1(), p2());
const maybe = (f, two) => { const a = f(); if (two) return [a, f()]; return [a, a]; };
const [q1, q2] = maybe(() => { let n = 0; return () => ++n; }, true);
q1(); q1();
say(q1(), q2());
const either = (f, yes) => { if (yes) return f(1); else return f(2); };
const e1 = either((x) => { let n = x; return () => ++n; }, false);
say(e1(), e1());
const inside = (f) => { const g = () => f(); return [g(), g()]; };
const [i1, i2] = inside(() => { let n = 0; return () => ++n; });
i1();
say(i1(), i2());
const rest = (...f) => [f[0](), f[0]()];
const [r1, r2] = rest(() => { let n = 0; return () => ++n; });
r1();
say(r1(), r2());
function through() { const f = arguments[0]; return [f(), arguments[0] === f && f()]; }
const [a1, a2] = through(() => { let n = 0; return () => ++n; });
a1();
say(a1(), a2());
const looks = (f) => { const all = []; for (const x of [1, 2]) all.push(f(x)); return all; };
const [l1, l2] = looks((x) => { let n = x; return () => ++n; });
l1();
say(l1(), l2());
const last = (f) => { try { return f(true); } catch { return f(false); } };
const w1 = last((bad) => { let n = bad ? 1 : 2; kept.push(() => n++); if (bad) throw 1; return () => n; });
kept[1](); kept[1]();
say(kept[1](), kept[2](), w1());
const closing = (f) => { try { return f(); } finally { f(); } };
closing(() => { let n = kept.length; kept.push(() => n++); });
kept[3]();
say(kept[3](), kept[4]());

// Called by itself.
const self = (function me(n) { let k = n; const g = () => k++; return n ? [g, ...me(n - 1)] : [g]; })(2);
say(self.map((f) => f()).join(), self.map((f) => f()).join());

// The shapes of bundlers.
var common = (cb, mod) => () => (mod || cb((mod = { exports: {} }).exports, mod), mod.exports);
var lazy = (fn, res, err) => () => {
  if (fn) try { res = fn(fn = 0); } catch (e) { err = [e]; }
  if (err) throw err[0];
  return res;
};
var needA = common((exports, module) => {
  var count = 0;
  exports.early = 'a1';
  var b = needB();
  exports.next = () => ++count;
  exports.seen = b.saw;
  exports.late = () => late;
  var late = 'later';
});
var needB = common((exports, module) => {
  var a = needA();
  class Box { constructor(x) { this.x = x; } get twice() { return this.x * 2; } static made = 3; }
  module.exports = { saw: a.early + (a.next === undefined), Box, own: () => typeof a.next };
});
const A = needA(), B = needB();
say(A.next(), needA().next(), A.seen, A.late(), new B.Box(4).twice, B.Box.made, B.own(), needB() === B, needA() === A);
var value, broken, tries = 0;
var init = lazy(() => { value = { n: 1 }; });
var fail = lazy(() => { tries++; broken = 1; throw new Error('no module'); });
init(); init();
say(value.n, tries);
tryIt('fail', fail);
tryIt('fail', fail);
say(tries, broken);
console.log(out.join('\n'));
