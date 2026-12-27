// `__proto__` in object literals.
const hide = (x) => (Date.now() > 0 ? x : null);
class A { constructor(v) { this.v = v; } hi() { return `hi ${this.v}`; } get twice() { return this.v * 2; } }
const data = hide({ v: 3, w: 4 });
const a = { ...data, __proto__: A.prototype };
console.log(a.hi(), a.twice, a instanceof A, Object.keys(a).join(), a.w, a);
const base = { name: "base", say() { return `${this.name}/${this.extra}`; } };
const b = { __proto__: base, extra: 1 };
console.log(b.say(), Object.keys(b).join(), b, "say" in b, b.hasOwnProperty("name"));
const c = { extra: "c", __proto__: b };
console.log(c.say(), Object.getPrototypeOf(c) === b);
const some = [base, null, 5, undefined, "text"].map((up) => ({ __proto__: up, x: 1, get y() { return typeof this.say; } }));
console.log(some.map((s) => s.y).join(), some.map((s) => "toString" in s).join(), some.map((s) => Object.keys(s).join("+")).join());
const list = [a, new A(9), b, c];
console.log(list.map((o) => (o instanceof A ? o.hi() : o.say())).join());
