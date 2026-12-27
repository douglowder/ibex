// Reads that find their property somewhere else than at home, again and again, while things change in between.
const text = JSON.stringify([{ kind: "a", n: 1 }, { n: 2, kind: "b", extra: true }, { n: 3 }, { kind: null, n: 4 }]);
const show = (...x) => console.log(x.map((y) => (typeof y === "function" ? "function" : typeof y === "symbol" ? "symbol" : JSON.stringify(y) ?? "undefined")).join(" "));

// Rows made by spreading parsed text: the same place sees a few shapes over and over.
const rows = [];
for (let i = 0; i < 6; i++) for (const body of JSON.parse(text)) rows.push({ id: rows.length, sku: "s" + rows.length, ...body });
const count = (kind) => rows.filter((r) => r.kind === kind).length;
show(count("a"), count("b"), count(null), count(undefined), count("a"));
let sum = 0;
for (const r of rows) sum += r.n + (r.extra ? 100 : 0);
show(sum);

// More shapes than a place can remember.
const many = [];
for (let i = 0; i < 40; i++) {
  const o = JSON.parse(`{${Array.from({ length: i % 20 }, (_, k) => `"p${k}":${k}`).concat(`"last":${i}`).join()}}`);
  many.push({ first: i, ...o });
}
const last = (o) => o.last;
let total = 0;
for (let k = 0; k < 3; k++) for (const o of many) total += last(o);
show(total, many.map(last).join());

// Everything that can be read from.
const read = (x) => {
  try {
    return x.where;
  } catch (e) {
    return e.constructor.name;
  }
};
const fn = () => 1;
fn.where = "function";
const arr = [1, 2];
arr.where = "array";
const things = [{ where: 1 }, JSON.parse('{"where":2}'), { ...JSON.parse('{"x":1,"where":3}') }, 5, "text", true, null, undefined, Symbol("s"), fn, arr, [3], new Map(), /x/, new Error("e"), Object.create(null), Object.create({ where: "above" })];
for (let k = 0; k < 3; k++) show(...things.map(read));

// What an object inherits changes.
const base = { ...JSON.parse('{"deep":1}') };
const middle = Object.create(base);
const top = Object.create(middle);
top.own = 0;
const deep = (o) => o.deep;
const gone = (o) => o.gone;
const all = () => show(deep(top), deep(middle), deep(base), gone(top), gone(middle), gone(base));
all();
all();
base.deep = 2;
all();
middle.deep = 3;
all();
delete middle.deep;
all();
base.gone = "came";
all();
middle.gone = "closer";
all();
delete base.gone;
delete middle.gone;
all();
Object.defineProperty(base, "deep", { get() { return 42; }, configurable: true });
all();
Object.defineProperty(base, "deep", { value: "again", configurable: true, writable: false, enumerable: true });
all();
delete base.deep;
all();
// Many names move what the prototype keeps outside.
base.deep = "kept";
all();
for (let i = 0; i < 30; i++) {
  base["more" + i] = i;
  if (i % 7 === 0) show(deep(top), top["more" + i], gone(top));
}
for (let i = 0; i < 80; i++) base["table" + i] = i;
all();
base.deep = "in a table";
all();
show(top.table79, middle.table3);

// Objects that become tables, and lose what they had.
const loose = { ...JSON.parse('{"here":1,"there":2}') };
const here = (o) => o.here;
show(here(loose), here(loose));
delete loose.here;
show(here(loose), here(loose));
loose.here = "back";
show(here(loose), here(loose));
for (let i = 0; i < 100; i++) loose["k" + i] = i;
show(here(loose), here(loose));
loose.here = "changed";
show(here(loose));

// A getter among the shapes, and one that comes later.
let asked = 0;
const lazy = { ...JSON.parse('{"a":1}'), get slow() { return ++asked; } };
const slow = (o) => o.slow;
const plain = { ...JSON.parse('{"slow":"plain"}') };
for (let k = 0; k < 3; k++) show(slow(plain), slow(lazy));
Object.defineProperty(plain, "slow", { get: () => ++asked });
show(slow(plain), slow(plain), asked);

// Few names.
const names = ["left", "right", "missing", "toString"];
const pair = { ...JSON.parse('{"right":"r","left":{"v":1}}') };
const other = { left: "L", ...JSON.parse('{"missing":0}') };
const proto = Object.create({ right: "inherited" });
const pick = (o, i) => o[names[i % 3]];
for (let k = 0; k < 9; k++) show(pick(pair, k), pick(other, k), pick(proto, k));
delete pair.left;
Object.getPrototypeOf(proto).left = "now";
for (let k = 0; k < 3; k++) show(pick(pair, k), pick(other, k), pick(proto, k));

// Numbers where text or nothing was.
const mixed = [1, 2.5, "t", null, { x: 1 }, undefined, -0, NaN].map((v) => ({ id: 0, ...JSON.parse("{}"), value: v }));
const twice = [];
for (let k = 0; k < 2; k++) for (const m of mixed) twice.push(Object.is(m.value, -0) ? "-0" : String(m.value));
show(twice.join());
