// What the errors say that JavaScript itself raises, in V8's words.
const show = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ': ' + e.message); } };
class A { }
class Taker { m({ a }) { return a; } static s({ a }) { return a; } constructor(q) { if (q) { const { z } = q.z; } } }
class My extends Error { constructor(m, o) { super(m, o); this.name = 'My'; } }
// Properties and calls.
{
  const u = [undefined, null, { a: 1, b: { c: null } }, 5, 'str', true, [1]], x = (i) => u[i], k = ['x', 'y'], s = { t: undefined };
  for (const i of [0, 1]) {
    const v = u[i];
    show(() => v.foo); show(() => v['foo bar']); show(() => v[k[0]]); show(() => v[0]); show(() => x(i).foo); show(() => { v.foo = 1; }); show(() => { v[k[1]] = 1; }); show(() => { v[3] = 1; });
    show(() => v()); show(() => v.foo()); show(() => x(i)()); show(() => { const { a } = v; }); show(() => { const [a] = v; }); show(() => { for (const a of v); }); show(() => [...v]);
    show(() => 'a' in v); show(() => delete v.a); show(() => { const { ...r } = v; return r; }); show(() => v[undefined]); show(() => v[null]);
  }
  const o = x(2);
  show(() => o.a()); show(() => o.z()); show(() => o.b.c()); show(() => o.b.c.d); show(() => o['a']()); show(() => o[k[0]]()); show(() => o.z.y); show(() => o.a.z.y); show(() => s.t()); show(() => (0, o.z)());
  show(() => x(3)()); show(() => x(4)()); show(() => x(4).foo()); show(() => x(6)()); show(() => x(6).foo()); show(() => { for (const q of x(3)); }); show(() => { const [q] = x(2); }); show(() => 'a' in x(3)); show(() => 1 instanceof x(3)); show(() => new Map([1])); show(() => new Map(5));
  show(() => x(2) instanceof x(6)); show(() => [].reduce((a, b) => a)); show(() => 'x'.repeat(-1)); show(() => new Array(-1)); show(() => (5).toFixed(101)); show(() => null.foo); show(() => undefined.foo);
}
// Patterns and spreads.
{
  const u = [undefined, null], o = { p: { q: undefined }, n: null }, x = (i) => u[i], k = 'key';
  for (const i of [0, 1]) {
    const v = u[i];
    show(() => { const { a } = v; }); show(() => { const { a, b } = v; }); show(() => { const { a: { b } } = { a: v }; }); show(() => { const {} = v; }); show(() => { const { ...r } = v; });
    show(() => { const { [k]: z } = v; }); show(() => { const { ['a' + k]: z, b } = v; }); show(() => { const { a } = x(i); }); show(() => { const { a } = o.p.q; }); show(() => { const { a } = o.n; });
    show(() => { const { a } = u[i]; }); show(() => { let a; ({ a } = v); }); show(() => { let a; [{ a }] = [v]; }); show(() => { const { 'a b': c } = v; }); show(() => { const { 0: c } = v; });
    show(() => { const f = ({ a }) => a; f(v); }); show(() => { const f = ({ a }, b) => a; f(); }); show(() => { const f = ([a]) => a; f(v); }); show(() => { const f = ([a] = v) => a; f(); });
    show(() => { const [a] = v; }); show(() => { const [a] = x(i); }); show(() => { let a; [a] = v; }); show(() => { const [[a]] = [v]; }); show(() => { for (const a of v); }); show(() => { for (const a of x(i)); });
    show(() => [...v]); show(() => [1, ...x(i)]); show(() => Math.max(...v)); show(() => Math.max(1, ...v)); show(() => new Set(v).size); show(() => new Map(v).size); show(() => { const { length } = v; });
  }
  for (const v of [5, true, {}, () => 1]) { show(() => { const [a] = v; }); show(() => { for (const a of v); }); show(() => [...v]); show(() => { const f = ([a]) => a; f(v); }); show(() => Math.max(...v)); show(() => { const [a] = o; }); show(() => [...o.p]); }
  show(() => { const { a } = null; }); show(() => { const { a } = undefined; }); show(() => { const [a] = null; }); show(() => [...5]); show(() => [...null]); show(() => new Taker({}).m()); show(() => new Taker().m()); show(() => Taker.s()); show(() => Taker.s(null));
}
// Unusual keys.
{
  let u;
  show(() => u[{}]); show(() => u[[1, 2]]); show(() => u[[]]); show(() => u[new Map()]); show(() => u[new A()]); show(() => u[null]); show(() => u[true]); show(() => u[1.5]); show(() => u[-0]); show(() => u['a b']); show(() => u[/x/g]);
  show(() => { u[{}] = 1; }); show(() => { u[[1, 2]] = 1; }); show(() => { u[new A()] = 1; }); show(() => { u[undefined] = 1; });
}
// Callbacks, also of empty arrays.
{
  show(() => [].reduce((a, b) => a));
  show(() => [1].reduce((a, b) => { throw new Error('q'); })); show(() => [1, 2].reduce((a, b) => { throw new Error('q'); })); show(() => [].reduce((a, b) => { throw new Error('q'); }, 5));
  show(() => [].reduceRight((a, b) => a)); show(() => [3].reduceRight((a, b) => a + 1)); show(() => [].map((x) => x.y).length); show(() => [].filter((x) => x.y).length); show(() => [].some((x) => x.y)); show(() => [].find((x) => x.y)); show(() => [].findLast((x) => x.y)); show(() => [].flatMap((x) => x.y).length);
  for (const f of [undefined, 5]) { show(() => [].map(f)); show(() => [].forEach(f)); show(() => [].reduce(f, 0)); show(() => [1].map(f)); show(() => [1].filter(f)); show(() => [1].sort(f).length); show(() => new Map([[1, 2]]).forEach(f)); show(() => [].some(f)); show(() => [].flatMap(f)); show(() => [].find(f)); show(() => new Set().forEach(f)); show(() => [].sort(f).length); show(() => Array.from([], f).length); show(() => new Promise(f)); show(() => 'abc'.replace('b', f)); show(() => 'abc'.replace('z', f)); }
}
// Everything that takes a function, given something else.
{
  show(() => [].map(undefined)); show(() => [1].forEach(undefined)); show(() => [].flatMap(undefined)); show(() => [].reduce(undefined, 0)); show(() => [].reduceRight(undefined, 0)); show(() => [].find(undefined)); show(() => [].findLast(undefined)); show(() => Array.from([], undefined)); show(() => new Set().forEach(undefined)); show(() => new Map().forEach(undefined)); show(() => [].sort(undefined)); show(() => [].toSorted(undefined)); show(() => new Promise(undefined)); show(() => queueMicrotask(undefined)); show(() => setTimeout(undefined, 0)); show(() => 'abc'.replace('b', undefined));
  show(() => [].map(5)); show(() => [1].forEach(5)); show(() => [].flatMap(5)); show(() => [].reduce(5, 0)); show(() => [].reduceRight(5, 0)); show(() => [].find(5)); show(() => [].findLast(5)); show(() => Array.from([], 5)); show(() => new Set().forEach(5)); show(() => new Map().forEach(5)); show(() => [].sort(5)); show(() => [].toSorted(5)); show(() => new Promise(5)); show(() => new Uint8Array(2).sort(5)); show(() => queueMicrotask(5)); show(() => setTimeout(5, 0)); show(() => 'abc'.replace('b', 5));
  show(() => [].map("a")); show(() => [1].forEach("a")); show(() => [].flatMap("a")); show(() => [].reduce("a", 0)); show(() => [].reduceRight("a", 0)); show(() => [].find("a")); show(() => [].findLast("a")); show(() => Array.from([], "a")); show(() => new Set().forEach("a")); show(() => new Map().forEach("a")); show(() => [].sort("a")); show(() => [].toSorted("a")); show(() => new Promise("a")); show(() => new Uint8Array(2).sort("a")); show(() => queueMicrotask("a")); show(() => setTimeout("a", 0)); show(() => 'abc'.replace('b', "a"));
  show(() => [].map({})); show(() => [1].forEach({})); show(() => [].flatMap({})); show(() => [].reduce({}, 0)); show(() => [].reduceRight({}, 0)); show(() => [].find({})); show(() => [].findLast({})); show(() => Array.from([], {})); show(() => new Set().forEach({})); show(() => new Map().forEach({})); show(() => [].sort({})); show(() => [].toSorted({})); show(() => new Promise({})); show(() => new Uint8Array(2).sort({})); show(() => queueMicrotask({})); show(() => setTimeout({}, 0)); show(() => 'abc'.replace('b', {}));
  show(() => [].map(null)); show(() => [1].forEach(null)); show(() => [].flatMap(null)); show(() => [].reduce(null, 0)); show(() => [].reduceRight(null, 0)); show(() => [].find(null)); show(() => [].findLast(null)); show(() => Array.from([], null)); show(() => new Set().forEach(null)); show(() => new Map().forEach(null)); show(() => [].sort(null)); show(() => [].toSorted(null)); show(() => new Promise(null)); show(() => new Uint8Array(2).sort(null)); show(() => queueMicrotask(null)); show(() => setTimeout(null, 0)); show(() => 'abc'.replace('b', null));
  show(() => [].map([])); show(() => [1].forEach([])); show(() => [].flatMap([])); show(() => [].reduce([], 0)); show(() => [].reduceRight([], 0)); show(() => [].find([])); show(() => [].findLast([])); show(() => Array.from([], [])); show(() => new Set().forEach([])); show(() => new Map().forEach([])); show(() => [].sort([])); show(() => [].toSorted([])); show(() => new Promise([])); show(() => new Uint8Array(2).sort([])); show(() => queueMicrotask([])); show(() => setTimeout([], 0)); show(() => 'abc'.replace('b', []));
  show(() => [].map(true)); show(() => [1].forEach(true)); show(() => [].flatMap(true)); show(() => [].reduce(true, 0)); show(() => [].reduceRight(true, 0)); show(() => [].find(true)); show(() => [].findLast(true)); show(() => Array.from([], true)); show(() => new Set().forEach(true)); show(() => new Map().forEach(true)); show(() => [].sort(true)); show(() => [].toSorted(true)); show(() => new Promise(true)); show(() => new Uint8Array(2).sort(true)); show(() => queueMicrotask(true)); show(() => setTimeout(true, 0)); show(() => 'abc'.replace('b', true));
}
// Causes.
{
  const e = new TypeError('no', { cause: 3 });
  console.log(e.cause, 'cause' in e);
  const f = new Error('x');
  console.log(f.cause, 'cause' in f);
  const g = new My('q', { cause: e });
  console.log(g.cause === e, g.message, g.name);
  const h = new My('q', {});
  console.log('cause' in h, h.cause);
  const i = new Error('u', { cause: undefined });
  console.log('cause' in i, i.cause);
  console.log(Object.keys(e));
}
