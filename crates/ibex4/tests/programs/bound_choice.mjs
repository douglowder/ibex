const pick = (x) => [x][Math.random() < 2 ? 0 : 1];
function who(a, b) { return [this && this.name, a, b].join(); }
const rest = function (...all) { return all.length + ":" + all.join(); };
const o = { name: "o" };
const f = pick(true) ? who : rest, g = pick(false) ? who : rest;
console.log(f.apply(o, [1, 2, 3]), g.apply(o, [1, 2, 3]));
console.log(f(...[1, 2, 3]), g(...[1, 2, 3]));
const h = (k, list) => k.apply(o, list); console.log(h(who, [1, 2]), h(rest, [1, 2]));
const c = (k, s, ...first) => (...more) => k.apply(s, first.concat(more)); console.log(c(who, o, 1)(2, 3), c(rest, o, 1)(2, 3));
console.log(f.bind(o, 1)(2, 3), g.bind(o, 1)(2, 3));
const t = (k) => k.call(o, 1, 2); console.log(t(who), t(rest));
