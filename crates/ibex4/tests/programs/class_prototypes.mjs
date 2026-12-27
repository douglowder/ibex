// The prototypes of classes as values.
const id = (x) => x;
class Node0 { constructor(x) { this.x = x } toJSON() { return { x: this.x } } get twice() { return this.x * 2 } raws(a) { return `${this.x}:${a}` } }
class Decl extends Node0 { constructor(x) { super(x); this.kind = 'decl' } raws(a) { return 'decl ' + Node0.prototype.raws.call(this, a) } }
class Rule extends Node0 { }
const proto = Node0.prototype;
console.log(proto === Node0.prototype, proto === Decl.prototype, Decl.prototype.raws === proto.raws, Rule.prototype.raws === proto.raws);
const list = [new Node0(1), new Decl(2), new Rule(3)];
for (const n of list) {
  console.log(n.raws === proto.raws, n.toJSON === Node0.prototype.toJSON, n.raws('q'), n.twice, JSON.stringify(n));
}
for (const name of ['raws', 'toJSON', 'none', 'constructor']) console.log(name, list.map((n) => n[name] === proto[name]).join());
console.log(proto.constructor === Node0, Object.keys(proto).length, proto instanceof Node0, Decl.prototype instanceof Node0, typeof proto);
Rule.prototype.extra = 5;
Rule.prototype.hello = function (a) { return this.x + a };
console.log(list[2].extra, list[2].hello(4), 'extra' in list[2], list[2].hasOwnProperty('extra'), list[1].extra);
Node0.prototype.shared = [1];
list[0].shared.push(2);
console.log(list.map((n) => n.shared.length).join(), id(list[1]).shared === proto.shared);
for (const k in list[2]) console.log('in', k);
console.log(Object.keys(list[2]).join(), JSON.stringify(list[2]), JSON.stringify(Rule.prototype));
delete Rule.prototype.extra;
console.log(list[2].extra, 'extra' in list[2]);
Decl.prototype.raws = function (a) { return 'new ' + a };
console.log(list[1].raws('z'), list[2].raws('z'));
console.log(list, proto, Rule.prototype, Decl.prototype);
