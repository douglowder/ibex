// Getters and setters that run while the properties of an object are gone through, and that hide, show, remove or add
// others.
const tag = Symbol("tag"), other = Symbol("other");
const changes = {
  keep() {},
  remove(o) { delete o.second; },
  hide(o) { Object.defineProperty(o, "second", { enumerable: false }); },
  show(o) { Object.defineProperty(o, "second", { enumerable: true }); },
  add(o) { o.extra = 44; },
  again(o) { delete o.second; o.second = 55; },
  symbol(o) { delete o[tag]; o[other] = 66; },
  unlist(o) { Object.defineProperty(o, tag, { enumerable: false }); },
};
function make(change) {
  const o = { get first() { changes[change](o); return 11; }, second: 22, last: 33, [tag]: 1 };
  if (change === "show") Object.defineProperty(o, "second", { enumerable: false });
  return o;
}
const symbols = (o) => Object.getOwnPropertySymbols(o).map((s) => s.description).join();
const ways = {
  keys: (o) => Object.keys(o),
  values: (o) => Object.values(o),
  entries: (o) => Object.entries(o),
  spread: (o) => { const c = { ...o }; return [c, symbols(c)]; },
  assign: (o) => { const c = Object.assign({}, o); return [c, symbols(c)]; },
  rest: (o) => { const { last, ...c } = o; return [c, symbols(c)]; },
  most: (o) => { const { last, nothing, ...c } = o; return [c, symbols(c)]; },
  json: (o) => JSON.stringify(o),
  in: (o) => { const all = []; for (const k in o) all.push(k, k === "first" ? o.first : 0); return all; },
  clone: (o) => { delete o[tag]; delete o[other]; const c = structuredClone(o); return [c, Object.keys(c)]; },
  into: (o) => { const c = Object.assign([5], o); return [Object.entries(c), symbols(c)]; },
};
for (const change in changes) {
  for (const way in ways) {
    if (way === "clone" && (change === "symbol" || change === "unlist")) continue;
    console.log(change, way, JSON.stringify(ways[way](make(change))));
  }
}
// Setters of what is copied to.
for (const change of ["remove", "hide", "show", "again"]) {
  const from = { first: 1, second: 2, last: 3 };
  if (change === "show") Object.defineProperty(from, "second", { enumerable: false });
  const to = { set first(value) { changes[change](from); }, second: 0 };
  console.log(change, JSON.stringify(Object.assign(to, from)), JSON.stringify(from));
  const items = Object.assign([5, 6], { first: 1, second: 2, last: 3 }), next = { set first(value) { changes[change](items); }, second: 0 };
  if (change !== "hide" && change !== "show") console.log(change, JSON.stringify(Object.assign(next, items)));
}
// Descriptors are asked for one at a time.
for (const change in changes) {
  const plans = { get first() { changes[change](plans); return { value: 1, enumerable: true }; }, second: { value: 2, enumerable: true }, last: { value: 3, enumerable: true } };
  if (change === "show") Object.defineProperty(plans, "second", { enumerable: false });
  if (change === "add") continue;
  if (change === "again") { console.log(change, (() => { try { return JSON.stringify(Object.defineProperties({}, plans)); } catch (e) { return e.name; } })()); continue; }
  if (change === "symbol") continue;
  if (change === "unlist") continue;
  console.log(change, JSON.stringify(Object.defineProperties({}, plans)));
}
// The same again and again, so that nothing remembered from the last time is used wrongly.
let sum = 0;
for (let i = 0; i < 50; i++) {
  const from = { first: 1, second: i, last: 3 }, to = { set first(v) { if (i % 7 === 3) delete from.second; }, second: -1 };
  sum += Object.assign(to, from).second;
  const { first, ...rest } = make(i % 2 ? "keep" : "remove");
  sum += rest.second ?? 1000;
}
console.log(sum);
