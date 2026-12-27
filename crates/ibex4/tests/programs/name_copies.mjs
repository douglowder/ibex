// Copies of objects made name by name, as programs do that give a new object what a configuration or another one has.
const hide = [(x) => x][Math.floor(Math.random())];
const out = [];
const say = (...a) => out.push(a.map((x) => typeof x === "string" ? JSON.stringify(x) : typeof x === "function" ? "function" : x && typeof x === "object" ? JSON.stringify(x) : String(x)).join(" "));

// ---- nodes of several kinds
const parts = [
  { type: "rule", selector: "a, b", nodes: 2, raws: { before: "\n", between: " " } },
  { type: "decl", prop: "color", value: "red", important: true, raws: { before: "", between: ":" } },
  { type: "comment", text: "x", size: 1.5, raws: { left: " ", right: " " } },
];
class Node {
  constructor(from = {}) {
    this.raws = {};
    for (const name in from) this[name] = from[name];
  }
  before() { return "method"; }
  clone() {
    const to = new this.constructor();
    for (const i in this) {
      if (!Object.prototype.hasOwnProperty.call(this, i)) continue;
      const value = this[i];
      const type = typeof value;
      if (i === "raws") {
        to.raws = {};
        for (const j in value) to.raws[j] = value[j];
      } else if (type === "object" && value !== null) to[i] = value.clone();
      else to[i] = value;
    }
    return to;
  }
}
function element(tag, config) {
  let key = null;
  const props = {};
  for (const k of Object.keys(config)) {
    if (k === "key") key = config[k]; else props[k] = config[k];
  }
  return { tag, key, props };
}
for (let round = 0; round < 3; round++) {
  for (const p of parts) {
    const n = new Node(p), c = n.clone();
    c.type += round;
    say(c.type, c.selector ?? "-", c.nodes ?? -1, c.prop ?? "-", c.value ?? "-", c.important === true, c.text ?? "-", c.size ?? 0.5, Object.keys(c).join(), c.raws, c.before(), n.type);
  }
  const e = element("a", { href: "/" + round, key: round, title: "t", onclick: () => round, tabindex: round / 2, class: null });
  say(e.tag, e.key, e.props.href.length, e.props.title, e.props.onclick, e.props.onclick(), e.props.tabindex + 1, e.props.class, Object.keys(e.props).join("|"));
}

// ---- trees whose copies have copies of what's in them
class Tree {
  constructor(from) { this.up = undefined; if (from) for (const k of Object.keys(from)) if (k === "nodes") { this.nodes = []; for (const x of from[k]) this.add(x); } else this[k] = from[k]; }
  add(x) { x.up = this; this.nodes.push(x); return this; }
  text() { return this.kind + (this.nodes ? "(" + this.nodes.map((x) => x.text()).join() + ")" : "") + (this.up ? "" : "!"); }
}
class Leaf extends Tree { constructor(from) { super(from); this.kind ??= "leaf"; } text() { return "<" + this.value + ">" + super.text(); } }
class Branch extends Tree { constructor(from) { super(from); this.kind ??= "branch"; this.nodes ??= []; } }
class Fork extends Branch { constructor(from) { super(from); this.wide = true; } }
function clone(x, up) {
  const to = new x.constructor();
  for (const k in x) {
    if (!Object.hasOwn(x, k)) continue;
    const v = x[k];
    if (k === "up") { if (up) to[k] = up; }
    else if (k === "link") to[k] = v;
    else if (Array.isArray(v)) to[k] = v.map((y) => typeof y === "object" ? clone(y, to) : y);
    else if (typeof v === "object" && v !== null) to[k] = clone(v);
    else to[k] = v;
  }
  return to;
}
const tree = new Branch({ nodes: [new Leaf({ value: 1 }), new Fork({ kind: "fork", nodes: [new Leaf({ value: "two", extra: { deep: { deeper: [3] } } })] }), new Leaf({ value: null })] });
tree.link = tree.nodes[0];
const same = clone(tree);
same.nodes[1].nodes[0].value = 2.5;
same.nodes[1].nodes[0].extra.deep.deeper.push("four");
say(tree.text(), same.text(), same.link === tree.nodes[0], same.nodes[0] === tree.nodes[0], same.nodes[1].up === same, same instanceof Branch, same.nodes[1] instanceof Fork, same.nodes[1].wide, tree.nodes[1].nodes[0].extra, same.nodes[1].nodes[0].extra);
for (const x of same.nodes) if (x.wide) say("wide", x.nodes.length); else if (x.value || x.extra) say("value", x.value); else say("nothing", Object.keys(x).join());

// ---- names worked out from other names
function options(from) {
  const to = {};
  for (const k in from) {
    if (k.startsWith("on")) to[k.slice(2).toLowerCase()] = from[k];
    else if (k.includes("-")) { const [a, b] = k.split("-"); to[a + b[0].toUpperCase() + b.slice(1)] = from[k]; }
    else to[k + "s"] = from[k];
  }
  return to;
}
say(options({ onClick: 1, onKeyUp: "k", "font-size": 12, "line-height": 1.5, name: "n", on: 0 }), options({ onClick: "c" }).click, options({ "font-size": null }).fontSize);
const pick = (o, ...names) => { const to = {}; for (const n of names) if (n in o) to[n] = o[n]; return to; };
say(pick({ a: 1, b: "2", c: [3] }, "a", "c", "d"), pick(new Leaf({ value: 1 }), "value", "text", "kind").kind);
const defaults = { a: 1, deep: { x: 1, y: [2] }, f: null };
function merge(a, b) { const to = {}; for (const o of [a, b]) for (const k of Object.keys(o)) { const v = o[k]; to[k] = v && typeof v === "object" && !Array.isArray(v) ? merge(to[k] ?? {}, v) : v; } return to; }
say(merge(defaults, { deep: { y: "why", z: { w: 1 } }, g: 2.5 }), merge(merge(defaults, {}), { a: undefined }), defaults);
const flags = {}; for (const w of ["ready", "set", "go", "set"]) flags[w] = (flags[w] ?? 0) + 1;
for (const w of ["ready", "set", "steady"]) say(w, flags[w], w in flags);
const by = {}; for (const p of parts) (by[p.type] ??= []).push(p); for (const k in by) say(k, by[k].length, by[k][0].raws);

// ---- tables and long lists of names as sources
const table = Object.create(null); for (let i = 0; i < 70; i++) table["n" + i % 40] = i; table.raws = { odd: 1 }; delete table[hide("n3")];
class Row { constructor(from) { for (const k in from) this[k] = from[k]; } copy() { return new Row(this); } }
const from = new Row(table), again = from.copy();
say(Object.keys(again).length, again.n5, again.n3, again.raws, again.n39, "n3" in again);
const marks = [Symbol("m"), Symbol.iterator];
const marked = { a: 1, [marks[0]]: "sym" }, plain = {}; for (const k in marked) plain[k] = marked[k]; say(plain[marks[0]], plain.a, Object.assign({}, marked)[marks[0]]);
const listed = Object.assign([1, 2], { x: "list" }), to = {}; for (const k in listed) to[k] = listed[k]; say(to, to[0], to.x, to.length);
const f = Object.assign(() => 1, { tag: "f", n: 2 }), g = {}; for (const k in f) g[k] = f[k]; say(g, g.name);
console.log(out.join("\n"));
