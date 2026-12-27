// Methods and properties of values that can be many things: text, numbers, arrays that are stored differently, patterns,
// maps, sets, the program's own objects, and nothing.
const log = [];
const say = (...a) => log.push(a.map((x) => typeof x === "string" ? x : JSON.stringify(x) ?? String(x)).join(" "));
const attempt = (f) => { try { return f(); } catch (e) { return e.name; } };

class Own {
  constructor(n) { this.n = n; }
  includes(x) { return "own " + (x === this.n); }
  indexOf(x) { return { at: x }; }
  every(f) { return "every " + f(this.n); }
  push(...x) { this.n += x.length; return "pushed " + this.n; }
  test(x) { return [x]; }
  get(k) { return "got " + k; }
  has(k) { return k; }
  map(f) { return f(this.n, 0); }
  slice(a, b) { return a + "-" + b; }
  toString(r) { return "Own(" + this.n + (r ? "," + r : "") + ")"; }
  get length() { log.push("length"); return this.n; }
  get size() { return "size of " + this.n; }
}
const kinds = [
  () => "some text, some more", () => 12.5, () => 255, () => [1, 2, 3], () => [1.5, -0, NaN], () => ["some", "b", "c"], () => [{ k: 1 }, null, undefined, "z"],
  () => [], () => [, 1, , 2], () => /som(e)/, () => /o/g, () => new Map([["some", 1], [3, "three"]]),
  () => new Set(["some", 3]), () => new Own(3), () => ({ n: 4, includes: () => "literal", length: 9, every: undefined }), () => null, () => undefined, () => true,
  () => Object.assign([7, 8], { extra: 1 }), () => Object.assign([7, 8], { push: (x) => "my push " + x, every: () => "my every" }), () => () => 1, () => Symbol.iterator, () => Object.create(null),
];
const make = (i) => kinds[i % kinds.length]();

// One place for each, reached by everything.
for (let i = 0; i < kinds.length; i++) {
  const x = make(i);
  const r = [];
  r.push(attempt(() => x.length), attempt(() => x.size));
  r.push(attempt(() => x.includes("some")), attempt(() => x.includes(3)), attempt(() => x.indexOf(2)));
  r.push(attempt(() => x.every((y) => y !== "b")), attempt(() => x.some((y) => y === 2)));
  r.push(attempt(() => { const y = x.map((y) => y); return typeof y === "string" || Array.isArray(y) ? y : typeof y; }));
  r.push(attempt(() => x.slice(1, 2)), attempt(() => x.test("awesome")), attempt(() => x.test("awesome")));
  r.push(attempt(() => x.get("some")), attempt(() => x.has("some")), attempt(() => typeof x === "function" ? "a function" : x.toString(16)));
  r.push(attempt(() => x.push(1, 2)), attempt(() => x.length));
  r.push(attempt(() => { let n = 0; x.forEach((y, k) => { n += k === undefined ? 1 : 2; }); return n; }));
  r.push(attempt(() => x.join("/")), attempt(() => x[1]), attempt(() => x["1"]), attempt(() => x[9]), attempt(() => x[-1]), attempt(() => x[0.5]));
  say(i, ...r.map((y) => typeof y === "function" ? "function" : y === undefined ? "undefined" : Object.is(y, -0) ? "-0" : typeof y === "number" ? String(y) : y));
}

// The same with typed arrays among the others.
for (const x of [new Uint8Array([3, 1, 2]), new Float64Array([0.5, 1]), [1, 2, 3], "3,1", new Own(3), null, { length: 7 }]) {
  const r = [attempt(() => x.length), attempt(() => x.includes(3)), attempt(() => x.indexOf(1)), attempt(() => x.every((y) => y > 1)), attempt(() => x.join("+"))];
  r.push(attempt(() => x[1]), attempt(() => x[7]), attempt(() => { let n = 0; x.forEach((y) => { n += y; }); return n; }));
  say(...r.map((y) => y === undefined ? "undefined" : typeof y === "number" ? String(y) : y));
}

// Arrays that may get anything under any name.
const names = ["push", "0", "more", "every", "length"];
function filled(k) {
  const a = [1, 2, 3];
  a[names[k % 5] + (k > 9 ? "x" : "")] = k % 5 === 4 && k < 10 ? 2 : (x) => "stored " + typeof x;
  return a;
}
for (let k = 0; k < 12; k++) {
  const a = filled(k);
  say(k, String(attempt(() => a.push(5))), String(attempt(() => a.every((x) => x > 0))), a.length, String(attempt(() => a.pop())), a.slice(1).length, a.concat([1]).length, Object.keys(a).join());
}
// A property that arrives between two calls at the same place.
const late = [1, 2];
const out = [];
for (let i = 0; i < 4; i++) {
  if (i === 2) late[["pu", "sh"].join("")] = function (x) { return "late " + x + this.length; };
  if (i === 3) delete late[["pu", "sh"].join("")];
  out.push(late.push(i));
}
say(out);

// Callbacks that change what they go over.
for (const x of [[1, 2, 3, 4], ["a", "b", "c"], [1.5, "x", {}], new Set([1, 2, 3]), new Map([[1, 2], [3, 4]])]) {
  const seen = [];
  let n = 0;
  attempt(() => x.forEach((y) => {
    seen.push(typeof y === "object" ? "{}" : y);
    if (n++ === 0) { if (Array.isArray(x)) { x.length = 2; x.push(9); } else if (x instanceof Set) { x.delete(2); x.add(5); } else { x.delete(3); x.set(7, 8); } }
  }));
  say(seen);
}
for (const x of [[5, 6, 7], ["p", "q"], [null, 1.25]]) {
  const y = x.map((v, i) => { if (i === 0) x[1] = "changed"; return v; }), z = x.filter((v, i) => { if (i === 0) x.pop(); return true; });
  say(y, z, x);
}
// What a call gives is used as what it can be.
const answers = [[1, 2], ["z"], new Own(1), new Own(2)].map((x) => x.every((y) => y === 1) === true ? "all" : x.every((y) => y === 1));
say(answers, [[3], new Own(3)].map((x) => typeof x.indexOf(3)));
const sum = [[1, 2, 3], new Set([4]), "56", 78, new Map([[1, 2]])].reduce((n, x) => n + (x.length ?? x.size ?? x), 0);
say(sum);
// Numbers.
for (const x of [255, "255", 1.5, true, [15], null]) say(attempt(() => x.toString(16)), attempt(() => x.toFixed(1)));
console.log(log.join("\n"));
