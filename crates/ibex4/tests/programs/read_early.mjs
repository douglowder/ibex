// What reads variables of functions that run once before they have a value.
const out = [];
const say = (...a) => out.push(a.map(String).join(' '));
const get = (f) => { try { return String(f()); } catch (e) { return `${e.name}: ${e.message}`; } };
let keep;

// A closure is called before the declarations.
(function () {
  const read = () => a, look = () => b, both = () => a + '/' + get(() => b);
  say(get(read), get(look), both());
  var a = 'A';
  say(get(read), get(look));
  let b = 'B';
  say(get(read), get(look), both());
})();

// The function throws halfway, and what it gave away runs later.
try {
  (function () {
    keep = { v: () => v, l: () => l, set() { v = 7; } };
    if (out.length) throw 1;
    var v = 1;
    let l = 2;
  })();
} catch (e) { say('caught', e); }
say(get(keep.v), get(keep.l));
keep.set();
say(get(keep.v));

// The same, two functions deep.
try {
  (() => {
    let outer = 'o';
    (() => {
      let inner = 'i';
      keep = [() => outer, () => inner, () => never, () => nor];
      if (out.length > 1) throw 'deep';
      let never = 'n';
    })();
    var nor = 'r';
  })();
} catch (e) { say('caught', e); }
say(...keep.map(get));

// Not thrown, but returned before it gets there.
const early = (function () {
  const f = () => x, g = () => y;
  if (out.length > 2) return [f, g];
  var x = 1;
  let y = 2;
  return [f, g];
})();
say(...early.map(get));

// Only on one of two ways.
const one = ((which) => {
  const f = () => x;
  if (which) { var x = 'set'; }
  return f;
})(out.length > 100);
say(get(one));

// By way of functions that the runtime calls.
(function () {
  say([1, 2].map(() => get(() => late)).join(', '));
  let late = 'x';
  say([1, 2].map(() => get(() => late)).join(', '));
})();
(function () {
  const o = { toString() { return String(late); } };
  say(`${o}`);
  var late = 'text';
  say(`${o}`);
})();

// Accessors and methods.
(function () {
  const o = { get x() { return hidden; } };
  say(get(() => o.x));
  let hidden = 4;
  say(get(() => o.x));
})();

// A class with a static part that looks at what comes later.
(function () {
  const f = () => after;
  class A { static a = get(f); static b = get(() => A.a); static { this.c = get(() => typeof A); } }
  let after = 1;
  say(A.a, A.b, A.c.slice(0, 7), f());
})();

// Function declarations are there from the start.
(function () {
  say(get(() => up(3)));
  function up(n) { return n + (typeof w) + typeof up; }
  var w = 1;
  say(up(4));
})();

// Assigned before its declaration, in a closure.
(function () {
  const set = (v) => { z = v; }, read = () => z;
  set('first');
  say(read());
  var z;
  say(read());
  var z = 'second';
  say(read());
})();

// Parameters have their values from the start.
(function (p, q = () => p) {
  say(q());
  p = 'changed';
  say(q());
  say(p, q());
})('given');

// Loops: the variable keeps its value from the last turn, a constant doesn't.
(function () {
  const fs = [];
  for (var i = 0; i < 2; i++) { var t; fs.push(() => [i, t].join(':')); if (i) say(fs[0]()); t = i; }
  say(fs.map((f) => f()).join(' '));
  const gs = [];
  for (let i = 0; i < 2; i++) { let t; gs.push(() => [i, t].join(':')); t = i; }
  say(gs.map((f) => f()).join(' '));
})();

// The program's own.
var first = () => second, third = () => fourth;
say(get(first), get(third));
var second = 2;
let fourth = 4;
say(get(first), get(third));
const outside = () => typeof laterOn;
say(outside());
var laterOn = {};
say(outside());
console.log(out.join('\n'));
