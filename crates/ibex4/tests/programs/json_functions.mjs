// `JSON.stringify` and `JSON.parse` with a function.
// Replacer.
{
  const hide = (x) => [x, "?"].at(0);
  const v = hide({ a: 1, b: [1, 2, { c: "x", d: undefined }], e: null, f() {}, g: true, h: { password: "x", i: [] }, j: {} });
  console.log(JSON.stringify(v, (k, x) => k === "password" ? undefined : x));
  console.log(JSON.stringify(v, (k, x) => typeof x === "number" ? x * 2 : x, 2));
  console.log(JSON.stringify(v, (k, x) => Array.isArray(x) ? x.length : x, "--"));
  console.log(JSON.stringify(v, function (k, x) { return this === v ? k : x; }));
}
// Replacer keys in order.
{
  const seen = []; JSON.stringify({ b: 1, a: [2, 3], 1: { x: 1 } }, (k, v) => { seen.push(k); return v; }); console.log(seen);
}
// Replacer map and set.
{
  const m = { tags: new Set(["a", "b"]), map: new Map([["x", 1], ["y", { z: 2 }]]), when: new Date(0) };
  console.log(JSON.stringify(m, (k, v) => v instanceof Set ? [...v] : v instanceof Map ? Object.fromEntries(v) : v, 1));
}
// Replacer date sees text.
{
  JSON.stringify({ d: new Date(5) }, (k, v) => { console.log(k, typeof v); return v; });
}
// Replacer toJSON of a class.
{
  class P { constructor(x) { this.x = x; } toJSON(k) { return { k, x: this.x }; } }
  console.log(JSON.stringify([new P(1), { p: new P(2) }], (k, v) => k === "x" ? v + 1 : v));
}
// Replacer root.
{
  console.log(JSON.stringify({ a: 1 }, () => undefined), JSON.stringify(5, (k, v) => k === "" ? [k, v] : v), JSON.stringify("x", (k, v) => k === "" ? { v } : v));
}
// Replacer throws.
{
  try { JSON.stringify({ a: 1 }, () => { throw new Error("no"); }); } catch (e) { console.log(e.message); }
}
// Replacer circular.
{
  const c = { a: {} }; c.a.b = c; try { JSON.stringify(c, (k, v) => v); } catch (e) { console.log(e.name, e.message.split("\n")[0]); }
  const seen2 = new Set(); console.log(JSON.stringify(c, (k, v) => { if (typeof v === "object" && v !== null) { if (seen2.has(v)) return "[Circular]"; seen2.add(v); } return v; }));
}
// Replacer maybe.
{
  const pick = (f) => JSON.stringify({ a: 1, b: 2 }, f); console.log(pick(["a"]), pick(null), pick((k, v) => k === "a" ? undefined : v), pick(undefined));
}
// Replacer sorted keys.
{
  const stable = (x) => JSON.stringify(x, (k, v) => v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a < b ? -1 : 1)) : v);
  console.log(stable({ b: 1, a: { d: 1, c: [{ z: 1, y: 2 }] } }));
}
// Replacer big space.
{
  console.log(JSON.stringify({ a: [1] }, (k, v) => v, 20)); console.log(JSON.stringify({ a: [1] }, (k, v) => v, "abcdefghijklmn")); console.log(JSON.stringify({ a: [1] }, (k, v) => v, -1), JSON.stringify([1], (k, v) => v, 1.9), JSON.stringify([1], (k, v) => v, NaN));
}
// Replacer numbers.
{
  console.log(JSON.stringify([NaN, -0, 1e21, 0.1, Infinity], (k, v) => v), JSON.stringify({ a: Symbol("x"), b: [Symbol("y"), undefined, () => 1] }, (k, v) => v));
}
// Reviver.
{
  console.log(JSON.parse('{"a":1,"b":[1,2,{"c":"2020-01-01T00:00:00.000Z"}],"d":null}', (k, v) => typeof v === "number" ? v * 2 : v));
  console.log(JSON.parse('{"a":1,"when":"2020-01-01T00:00:00.000Z"}', (k, v) => k === "when" ? new Date(v) : v).when.getTime());
}
// Reviver deletes.
{
  console.log(JSON.parse('{"a":1,"b":2,"c":{"a":3,"d":4}}', (k, v) => k === "a" ? undefined : v), JSON.parse("[1,2,3]", (k, v) => v === 2 ? undefined : v));
}
// Reviver order.
{
  const ks = []; JSON.parse('{"b":[10,20],"a":{"x":1},"1":0}', (k, v) => { ks.push(k); return v; }); console.log(ks.join());
}
// Reviver replaces objects.
{
  class Money { constructor(n) { this.n = n; } text() { return "$" + this.n; } }
  const back = JSON.parse('{"total":{"$money":5},"items":[{"price":{"$money":2}}]}', (k, v) => v && typeof v === "object" && "$money" in v ? new Money(v.$money) : v);
  console.log(back.total.text(), back.items[0].price.text(), back.items.length);
}
// Reviver root.
{
  console.log(JSON.parse("5", (k, v) => v + 1), JSON.parse('"x"', (k, v) => [k, v]), JSON.parse("{}", () => 1));
}
// Reviver bad text.
{
  try { JSON.parse("{", (k, v) => v); } catch (e) { console.log(e.name); }
}
// Reviver not a function.
{
  console.log(JSON.parse("[1]", null), JSON.parse("[1]", 5), ["1", "2"].map(JSON.parse));
}
// Reviver sets and maps.
{
  const r = JSON.parse('{"set":{"@set":[1,2]},"map":{"@map":[["a",1]]}}', (k, v) => v?.["@set"] ? new Set(v["@set"]) : v?.["@map"] ? new Map(v["@map"]) : v); console.log(r, r.set.has(1), r.map.get("a"));
}
