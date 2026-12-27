// `new Set(array)` fills a table of the right size at once. Whatever the array holds, that must look like adding one by one.
const slow = (list) => { const s = new Set(); for (const x of list) s.add(x); return s; };
const show = (s) => [...s].map((x) => Object.is(x, -0) ? "-0" : typeof x === "symbol" || typeof x === "function" ? typeof x : typeof x + ":" + String(x)).join(",");
let bad = 0;
function check(list, more) {
  const a = new Set(list), b = slow(list);
  for (const x of more) { a.add(x); b.add(x); }
  if (more.length > 1) { a.delete(more[0]); b.delete(more[0]); }
  const same = a.size === b.size && show(a) === show(b) && list.every((x) => a.has(x) === b.has(x)) && more.every((x) => a.has(x) === b.has(x));
  if (!same) { bad++; console.log("different", list.length, a.size, b.size); }
  return a.size;
}
const join = (a, b) => a + b;
const texts = (n, m) => Array.from({ length: n }, (_, i) => join("key", (i * 7) % m));
const ints = (n, m) => Array.from({ length: n }, (_, i) => (i * 13) % m - 3);
const doubles = (n, m) => Array.from({ length: n }, (_, i) => ((i * 13) % m) / 4 - 1);
for (const n of [0, 1, 2, 7, 8, 9, 15, 16, 17, 31, 32, 33, 100, 1023, 1024, 1025, 1030, 2100]) {
  const sizes = [];
  for (const m of [1, 5, n + 1, 3 * n + 1]) {
    sizes.push(check(texts(n, m), ["key1", "other", "key3"]), check(ints(n, m), [5, -0, 1e9, 2.5]), check(doubles(n, m), [0, -1, "0", NaN]));
  }
  console.log(n, sizes.join(" "));
}
// Everything at once: zeros of both signs, NaN, equal texts made in different ways, wide text, objects and holes.
const o = {}, f = () => 1, y = Symbol("s"), long = "x".repeat(40);
const mixed = [0, -0, NaN, 0 / 0, "a", join("", "a"), join(long, "é"), long + "é", join(long, "日"), long + "日", o, {}, o, f, f, y, y, null, undefined, , true, false, true, 1, 1.0, "1", 1.5, 2 ** 31, 2 ** 31, -(2 ** 31)];
const s = new Set(mixed);
console.log(s.size, show(s), s.has(-0), s.has(join("x".repeat(40), "日")), s.has(undefined), s.has("b"));
check(mixed, [0, "a", o]);
// What was there while it was filled stays alive.
const kept = [];
for (let i = 0; i < 300; i++) kept.push(new Set([join("t", i), join("u", i), [i], { i }]));
let sum = 0;
kept.forEach((k, i) => { const [t, u, a, b] = k; if (t === "t" + i && u === "u" + i && k.has("u" + i)) sum += a[0] + b.i; });
console.log(sum, bad);
// Going over one that is added to.
const grown = new Set([1, 2, 3]);
for (const x of grown) if (x < 40) grown.add(x + 3);
console.log(grown.size, [...grown].slice(-3).join());
