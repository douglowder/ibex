// Proxies for objects of classes, as PostCSS makes them, and among other things.
const hide = (x) => (Date.now() > 0 ? x : null);
{
  class Node1 {
    constructor(kind, value) { this.kind = kind; this.value = value; this.parent = undefined; }
    get up() { return this.parent; }
    mark() { this.dirty = true; return this; }
    describe() { return `${this.kind}:${this.value}`; }
    toProxy() {
      if (!this.cache) this.cache = new Proxy(this, this.handler());
      return this.cache;
    }
    handler() {
      return {
        get(node, prop) {
          if (prop === "proxyOf") return node;
          if (prop === "root") return () => node.root().toProxy();
          return node[prop];
        },
        set(node, prop, value) {
          if (node[prop] === value) return true;
          node[prop] = value;
          if (prop === "value") node.mark();
          return true;
        },
      };
    }
    root() { let n = this; while (n.parent) n = n.parent; return n; }
  }
  class List extends Node1 {
    constructor(nodes) { super("list", nodes.length); this.nodes = nodes; for (const n of nodes) n.parent = this; }
    each(f) { for (let i = 0; i < this.nodes.length; i++) if (f(this.nodes[i], i) === false) return false; return undefined; }
    handler() {
      return {
        get(node, prop) {
          if (prop === "proxyOf") return node;
          if (!node[prop]) return node[prop];
          if (prop === "each" || (typeof prop === "string" && prop.startsWith("walk"))) return (...args) => node[prop](...args.map((i) => (typeof i === "function" ? (child, index) => i(child.toProxy(), index) : i)));
          if (prop === "root") return () => node.root().toProxy();
          if (prop === "nodes") return node.nodes.map((i) => i.toProxy());
          return node[prop];
        },
        set(node, prop, value) {
          node[prop] = value;
          return true;
        },
      };
    }
  }
  const list = new List([new Node1("decl", "red"), new Node1("decl", "blue"), new List([new Node1("deep", "x")])]);
  const p = list.toProxy();
  console.log(p.kind, p.nodes.length, p.proxyOf === list, p === list.toProxy(), p.root() === p);
  p.each((c, i) => { console.log(i, c.kind, c.value, c.describe(), c.up === list, c.root() === p); c.value = c.value + "!"; });
  console.log(list.nodes.map((n) => `${n.value} ${n.dirty}`).join(", "));
  console.log(p instanceof List, p instanceof Node1, p.nodes[0] instanceof List, p.nodes[0] instanceof Node1);
  for (const k in p.nodes[0]) if (k !== "parent" && k !== "cache") console.log(k, p.nodes[0][k]);
  console.log(Object.keys(p.nodes[1]).join(), Object.prototype.hasOwnProperty.call(p, "nodes"), p.hasOwnProperty === Object.prototype.hasOwnProperty);
  const m = new Map([[p, 1]]);
  console.log(m.get(p), m.get(list), new Set([p, p]).size);
}
// What a proxy does with promises, inside classes, with inheritance, arrays of them, and with the names every object has.
const order = [];
const task = new Proxy({ n: 1 }, { get(t, k) { order.push(`get ${String(k)}`); return k === "then" ? (f) => f("from then") : t[k]; } });
const plain = new Proxy({ n: 2 }, { get(t, k) { order.push(`plain ${String(k)}`); return t[k]; } });
async function main() {
  console.log(await task);
  const back = await plain;
  console.log(back === plain, back.n);
  const f = async () => plain;
  console.log((await f()).n);
  console.log(await Promise.all([task, plain, 3]).then((l) => l.map((x) => typeof x)));
  Promise.resolve(plain).then((x) => console.log("last", x.n));
}
await main();
console.log(order.join(", "));

class Base { constructor() { this.base = 1; } hello() { return `hello ${this.name}`; } set both(v) { this.one = v; this.two = v; } get both() { return `${this.one}${this.two}`; } }
class Sub extends Base { constructor(name) { super(); this.name = name; } hello() { return super.hello() + "!"; } }
const seen = [];
const p = new Proxy(new Sub("sub"), { get(t, k, me) { seen.push(String(k)); return t[k]; }, set(t, k, v) { seen.push(`set ${String(k)}`); t[k] = v; return true; } });
console.log(p.hello(), p.base, p instanceof Sub, p instanceof Base, p.constructor === Sub, p.constructor.name);
p.both = "z";
console.log(p.both, p.one, p.two, Object.getPrototypeOf(p) === Sub.prototype);
const { name, base, ...others } = { ...hide({ name: 1 }) };
console.log(name, base, others);
console.log(p.hasOwnProperty("name"), Object.hasOwn(p, "zip"), Object.prototype.hasOwnProperty.call(p, "base"));
console.log(seen.join(" "));

// One that's read by code that also gets other things.
const read = (x) => x.size;
console.log([new Map([[1, 2]]), new Proxy({ size: 5 }, {}), { size: "s" }, new Set([1, 2, 3])].map(read));
const len = (x) => x.length;
console.log([[1, 2], "abc", new Proxy({ length: 9 }, {}), { length: 4 }].map(len));
const call = (x, a) => x.get(a);
console.log([new Map([["k", "map"]]), new Proxy({ get(a) { return `own ${a} ${typeof this}`; } }, {})].map((x) => call(x, "k")).join());
const inner = 1;
// Optional chains and nullish things among them.
const deep = [new Proxy({ in: { a: 1 } }, {}), undefined, null, { in: undefined }];
console.log(deep.map((d) => d?.in?.a), deep.map((d) => (d ? d.in : "none")));
const count = new Proxy({}, { get: (t, k) => (k in t ? t[k] : 0) });
for (const w of hide("the cat and the dog and the bird").split(" ")) count[w]++;
console.log(count.the, count.and, count.bird, count.fish, Object.keys(count).join());
{
  // The handler's own reads run getters with the object itself.
  class A { v = 1; get w() { return this === p ? "proxy" : this.v; } set w(x) { this.v = this === p ? "proxy" : x; } }
  const p = new Proxy(new A(), { get(t, k) { return t[k]; }, set(t, k, x) { t[k] = x; return true; } });
  p.w = 7;
  console.log(p.w, p.v);
}
{
  class A { constructor(n) { this.n = n; } }
  class B extends A {}
  const through = (x) => new Proxy(x, { get: (t, k) => (k === "n" ? t[k] + 100 : t[k]) });
  for (const x of [new A(1), new B(2), through(new A(3)), through(new B(4)), { n: 5 }, through({ n: 6 })]) {
    if (x instanceof B) console.log("B", x.n, x instanceof A);
    else if (x instanceof A) console.log("A", x.n, x.constructor === A);
    else console.log("neither", x.n);
  }
  const one = through(new B(7));
  if (one instanceof A) console.log("yes", one.n); else console.log("no", one.n);
  console.log(one instanceof B ? one.n : -one.n);
}
