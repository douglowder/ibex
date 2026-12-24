// Things that only some of what a value can be doesn't have yet.
const log = (...a) => console.log(...a);
const pick = (i) => [{ normalize: () => 'mine', bind: 5 }, 'text', [1], () => 1, new Map()][i];
log(pick(0).normalize(), pick(0).bind, pick(2).bind, pick(4).bind); const f = (x) => x.toLocaleString ? 'has' : 'not'; log(typeof f);
class A { normalize() { return 'A'; } } class B { normalize() { return 'B'; } } const all = [new A(), new B(), new A()]; const mixed = [...all, 'x'.length > 5 ? 'y' : new B()]; log(mixed.map((x) => x.normalize()).join());
const fns = [(x) => x, class {}, Array, function named() {}]; log(fns.map((f) => f.constructor === Function).join(), fns[0] instanceof Function, ({}) instanceof Function, Function.name, typeof Function, (() => 1).constructor.name);
const v = [1, 'a', null, undefined, {}, [], () => 1]; log(v.map((x) => x?.constructor?.name).join());
