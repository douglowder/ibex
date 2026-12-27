// Proxies: functions of the handler for reading, writing, looking for and deleting, some of them missing.
const hide = (x) => (Date.now() > 0 ? x : null);
{
  const log = [];
  const t = { a: 1, b: "two", m() { return this.a; } };
  const p = new Proxy(t, {
    get(target, name, me) {
      log.push(`get ${String(name)}`);
      if (name === "me") return me;
      return target[name];
    },
    set(target, name, value) {
      log.push(`set ${String(name)}`);
      target[name] = value;
      return true;
    },
    has(target, name) {
      log.push(`has ${String(name)}`);
      return name === "magic" || name in target;
    },
    deleteProperty(target, name) {
      log.push(`delete ${String(name)}`);
      return delete target[name];
    },
  });
  console.log(p.a, p.b, p.m(), p.me === p, p.none);
  p.a = 5;
  console.log(t.a, p.m());
  console.log("magic" in p, "a" in p, "zz" in p);
  p.extra = "x";
  console.log(delete p.extra, t.extra, "extra" in t);
  for (const k of ["a", "b", "a"]) console.log(k, p[k]);
  console.log(typeof p, p === t, !p, p == null);
  console.log(log.join(", "));
}
// Handlers without some functions, with captured variables, several handlers, errors, symbols and computed names.
const say = (f) => { try { return f(); } catch (e) { return `${e.name}: ${e.message}`; } };
{
  // No functions at all: everything goes to the target.
  const t = { a: 1, list: [1, 2] };
  const p = new Proxy(t, {});
  p.b = 2;
  p.a++;
  p.list.push(3);
  console.log(p.a, t.b, t.a, t.list.length, "b" in p, delete p.b, "b" in t, Object.keys(p).join());
  for (const k in p) console.log(k);
}
{
  // Variables of the function around the handler.
  const watch = (target, seen) => new Proxy(target, {
    get(t, k) { seen.push(k); return t[k]; },
    set(t, k, v) { seen.push(`${String(k)}=${v}`); t[k] = v; return true; },
  });
  const one = [], two = [];
  const a = watch({ x: 1, y: 2 }, one), b = watch({ x: 10, z: 30 }, two);
  a.x += b.x;
  b.z = a.y;
  console.log(a.x, b.z, one.join(), two.join());
  const all = [a, b, { x: 7 }];
  console.log(all.map((o) => o.x).join(), one.length, two.length);
}
{
  // `this` in the handler, and changing it later.
  const h = { n: 0, get(t, k) { this.n++; return t[k]; } };
  const p = new Proxy({ v: "v" }, h);
  const first = p.v + p.v;
  h.get = (t, k) => `other ${String(k)}`;
  console.log(first, h.n, p.v, h.n);
  h.get = undefined;
  console.log(p.v);
}
{
  // Refusing a store.
  const p = new Proxy({ v: 1 }, { set(t, k, v) { if (k === "v") return false; t[k] = v; return 1; }, deleteProperty(t, k) { return k !== "v" ? delete t[k] : 0; } });
  console.log(say(() => { p.v = 2; return "stored"; }), p.v);
  console.log(say(() => { p.w = 2; return "stored"; }), p.w);
  console.log(say(() => delete p.v), say(() => delete p.w), p.v, p.w);
}
{
  // Names worked out while running, and numbers.
  const names = hide(["a", "b", "c"]);
  const seen = [];
  const p = new Proxy({ a: 1, b: 2, 7: "seven" }, { get(t, k) { seen.push(typeof k + ":" + String(k)); return t[k]; }, has(t, k) { seen.push(`has ${String(k)}`); return k in t; } });
  for (const n of names) console.log(n, p[n], n in p);
  console.log(p[7], p[names.length + 4], 7 in p);
  console.log(seen.join(" "));
}
{
  // Symbols.
  const s = Symbol("mine"), other = Symbol("other");
  const t = { [s]: "found", plain: 1 };
  const p = new Proxy(t, { get(t, k) { return typeof k === "symbol" ? `sym ${String(k)} ${String(t[k])}` : t[k]; } });
  console.log(p[s], p.plain);
  p[other] = 3;
  console.log(t[other], other in p, s in p);
}
{
  // Proxies as keys, in conditions, in arrays, and printed.
  const t = { a: 1 };
  const p = new Proxy(t, { get: (t, k) => (k === "a" ? 100 : t[k]) });
  const w = new WeakMap([[p, "p"], [t, "t"]]);
  console.log(w.get(p), w.get(t), [t, p].indexOf(p), [p].includes(t), p ? "yes" : "no", p === hide(p), typeof hide(p));
  const { a, ...rest } = t;
  const { a: b } = p;
  console.log(a, b, rest);
  console.log(p);
}
console.log(say(() => new Proxy(hide(1), {})), say(() => new Proxy({}, hide(null))));
{
  // More names than have copies of their own.
  const p = new Proxy({}, { get: (t, k) => k.length });
  let n = 0;
  for (let i = 0; i < 300; i++) n += p["x".repeat(i)];
  console.log(n, p[hide("abc")], p.four);
}
