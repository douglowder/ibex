// Proxies made by a function, and what their handlers change.
const hide = (x) => (Date.now() > 0 ? x : null);
// Each of these handlers has variables of its own.
const make = (by, log) => new Proxy({ a: by }, {
  get(t, k) { log.push(k); return k in t ? t[k] : by; },
  set(t, k, x) { log.push([k, x, by]); t[k] = x; by = x; return true; },
  has: (t, k) => k === by || k in t,
  deleteProperty(t, k) { log.push(-1); return delete t[k]; },
});
const one = [], two = [], p = make(5, one), q = make("five", two);
console.log(p.a, p.b, q.a, q.b, p[hide("c")], q[hide("c")]);
p.b = 6; q.b = "six";
console.log(p.c, q.c, "five" in q, "six" in q, "zero" in p, delete p.b, p.b, one, two);
// What a handler changes is read again, whatever ran it.
let hits = 0;
const r = new Proxy({ x: 1 }, {
  has(t, k) { hits++; return k in t; },
  set(t, k, x) { hits += 10; t[k] = x; return true; },
  deleteProperty(t, k) { hits += 100; return delete t[k]; },
  get(t, k) { hits += 1000; return t[k]; },
});
{
  const a = hits, b = "x" in r, c = hits, d = hide("y") in r, e = hits;
  r.x = 2;
  const f = hits;
  r[hide("y")] = 3;
  const g = hits;
  delete r.x;
  const h = hits;
  delete r[hide("y")];
  const i = hits, j = r.x, k = hits, l = r[hide("y")], m = hits;
  console.log(a, b, c, d, e, f, g, h, i, j, k, l, m);
}
// The same for a property of something else.
const seen = { n: 0 };
const s = new Proxy({}, { has() { seen.n++; return true; }, set() { seen.n += 10; return true; }, deleteProperty() { seen.n += 100; return true; } });
{
  const a = seen.n, b = "x" in s, c = seen.n;
  s.x = 2;
  const d = seen.n;
  s[hide("y")] = 3;
  const e = seen.n;
  delete s.x;
  const f = seen.n;
  delete s[hide("z")];
  console.log(a, b, c, d, e, f, seen.n);
}
// Methods of things that may be proxies, called without being read first.
class Cat { constructor(n) { this.n = n; } say(x) { return `${this.n} ${x}`; } }
class Dog { constructor(n) { this.n = n; } say(x) { return `${x} ${this.n}`; } }
const named = new Proxy(new Cat("proxy"), { get: (t, k) => (k === "say" ? (x) => `(${t.say(x)})` : t[k]) });
const all = [new Cat("cat"), new Dog("dog"), named, new Cat("cat2"), { n: 4, say() { return this.n; } }];
for (const x of all) console.log(x.say("a"), x.say?.("b"), x.n);
for (const x of [...all, "text", 5, null]) try { console.log(x.say("c")); } catch (e) { console.log(e.name); }
for (const x of [new Set([1]), new Map([[1, 2]]), [1], new Proxy({}, { get: () => (k) => `asked for ${k}` })]) console.log(x.has?.(1), x.includes?.(1));
class Bag { has(x) { return `bag ${x}`; } }
for (const x of [new Set([1]), new Bag(), new Map([[1, 2]]), new Proxy({}, { get: (t, k) => (y) => `asked for ${String(k)} ${y}` }), { has: 5 }, new Bag()]) {
  try { console.log(x.has(1)); } catch (e) { console.log(e.name, e.message); }
}
// What a handler has captured may turn out to be more after the first question.
const nest = (x) => new Proxy({ x }, { get(t, k) { return k === "up" ? nest([x]) : k === "it" ? x : t[k]; } });
console.log(nest(1).it, nest(1).up.it, nest(1).up.up.it, nest("a").up.x);
// Variables at the top that a handler changes.
let total = 0;
const adds = new Proxy({}, { set(t, k, x) { total += x; t[k] = x; return true; }, deleteProperty(t, k) { total = -total; return delete t[k]; } });
const put = (k, x) => { const a = total; adds[k] = x; const b = total; delete adds[k]; return [a, b, total].join(); };
console.log(put(hide("a"), 1), put(hide("b"), 5));
