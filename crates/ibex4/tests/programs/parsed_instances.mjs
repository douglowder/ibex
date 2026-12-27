// with: --adopt
// Objects of a class made again from JSON that the program wrote itself.
class Node {
  constructor(defaults = {}) {
    this.raws = {};
    for (const name in defaults) {
      if (name === "nodes") {
        this.nodes = [];
        for (const node of defaults[name]) this.add(node);
      } else {
        this[name] = defaults[name];
      }
    }
  }
  add(node) {
    node.parent = this;
    this.nodes.push(node);
    return this;
  }
  toJSON() {
    const out = {};
    for (const name in this) {
      if (name === "parent" || name === "given") continue;
      const value = this[name];
      out[name] = Array.isArray(value) ? value.map((x) => (x && x.toJSON ? x.toJSON() : x)) : value && value.toJSON ? value.toJSON() : value;
    }
    return out;
  }
}
class Rule extends Node {
  constructor(defaults) {
    super(defaults);
    this.given = this.type === "rule" ? 1 : this.type === undefined ? 0 : 2;
    this.type = "rule";
    if (!this.nodes) this.nodes = [];
  }
  toString() {
    const a = this.raws.before || "", b = this.raws.between || " ";
    return a + this.selector + b + "{" + this.nodes.map((x) => x.toString()).join(";") + "}";
  }
}
class Decl extends Node {
  constructor(defaults) {
    super(defaults);
    this.type = "decl";
  }
  toString() {
    const at = this.source ? " @" + this.source.start.line + ":" + this.source.start.column : "";
    return this.prop + (this.raws.between || ": ") + this.value + (this.important ? " !important" : "") + at;
  }
}
const make = (x) => {
  const { nodes, ...rest } = x;
  if (nodes) rest.nodes = nodes.map(make);
  if (x.type === "rule") return new Rule(rest);
  if (x.type === "decl") return new Decl(rest);
  throw new Error("Unknown node type: " + x.type);
};
const at = (line, column) => ({ line, column });
const rule = new Rule({ selector: "a", source: { start: at(1, 1), end: at(3, 2), kind: "file" } });
rule.raws.before = "\n";
rule.add(new Decl({ prop: "color", value: "red", source: { start: at(2, 3), end: at(2, 13), kind: "text" } }));
rule.add(new Decl({ prop: "margin", value: "0 auto", important: true, raws: { between: ":" }, source: { start: at(3, 3) } }));
rule.add(new Decl({ prop: "width", value: "1px" }));
const text = JSON.stringify(rule);
console.log(text);
const again = make(JSON.parse(text));
console.log(again.toString());
console.log(rule.given, again.given, again instanceof Rule, again.nodes[0] instanceof Decl, again.nodes[0].parent === again);
for (const x of again.nodes) {
  const s = x.source;
  console.log(x.type, x.prop, x.value, x.important, x.raws.between, s && s.start.line * 100 + s.start.column, s && s.end && s.end.line);
  // The program knows such texts by where they are.
  console.log(x.type === "decl", s && s.kind === "text", s && s.kind === "file", s && { text: 1, file: 2 }[s.kind]);
}
again.nodes[0].source.start.line += 5;
again.nodes[0].raws.between = " = ";
again.extra = [1, 2];
console.log(again.toString());
console.log(JSON.stringify(again));
console.log(Object.keys(again).join(), Object.keys(again.nodes[1]).join());
try {
  make({ type: "comment" });
} catch (e) {
  console.log(e.message);
}

// Parsed objects can be reached by both names, and what's written by one is there by the other.
const json = JSON.parse('{"selector":"b","source":{"start":{"line":10,"column":20}},"note":"kept","more":[],"none":null,"on":true,"n":1.5}'.replace('"more":[],', ""));
const b = new Rule(json);
json.source.start.line = 77;
b.source.start.column = 88;
json.source.start.mark = "new";
b.source.start.own = { deep: [1, "two"] };
console.log(b.source.start.line, json.source.start.column, b.source.start.mark, json.source.start.own.deep.length, JSON.stringify(b));
console.log(b.source === json.source, b.note, b.none, b.on, b.n, b.missing, "note" in b, "missing" in b);
for (const name in b) console.log(name, typeof b[name]);
// The same object once more, a copy, and one that has more than the program ever gives.
const c = new Rule(json), d = new Rule({ ...json, selector: "copied" }), e = new Rule(structuredClone(json));
c.source.start.line++;
console.log(b.source.start.line, d.source.start.line, e.source.start.line, d.selector, d.source === json.source, e.source === json.source);
const more = JSON.parse('{"selector":"c","source":{"start":{"line":1,"column":2,"offset":3,"why":"because"},"id":"<x>"},"raws":{"semicolon":false,"n":1}}');
const f = new Rule(more);
console.log(f.source.start.offset, f.source.start.why, f.source.id, f.raws.semicolon, f.raws.before, f.toString(), JSON.stringify(f));
// The program's own objects go through the same loop.
const own = { selector: "d", source: { start: at(5, 6) } };
const g = new Rule(own);
g.source.start.line = 50;
console.log(own.source.start.line, g.source === own.source, new Rule(g).source === own.source);
