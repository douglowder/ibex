// What `console.log` makes of `%s` and the like, of `Symbol.toStringTag`, and of names.
{
  const log = (...a) => console.log(...a);
  class K { toString() { return "K!"; } } class L extends K {} class M { x = 1; } class E2 extends Error { constructor(m) { super(m); this.name = "E2"; } }
  const s = Symbol("q");
  console.log("%s", "x"); console.log("%s"); console.log("%%"); console.log("%% %s", 1); console.log("a%", 1); console.log("%s %s", 1); console.log("%s", 1, 2, "z"); console.log("%x", 1); console.log("100%", "a", { b: 1 });
  console.log("%s|%s|%s|%s|%s", 1.5, -0, true, null, undefined);
  console.log("%s", { a: 1, b: { c: 1 } }); console.log("%s", [1, [2, [3]]]); console.log("%s", new K()); console.log("%s", new L()); console.log("%s", new M()); console.log("%s", s); console.log("%s", new Map([[1, { a: 1 }]]));
  console.log("%s", { toString() { return "own"; } }); console.log("%s", { toString: 5 }); console.log("%s", /a/g);
  console.log("%d|%d|%d|%d|%d|%d", 1.5, "42", "x", null, undefined, true); console.log("%d", {}); console.log("%d", { valueOf() { return 7; } }); console.log("%d", s); console.log("%d", -0); console.log("%d", [5]);
  console.log("%i|%i|%i|%i", 1.9, "42.9px", "x", -0); console.log("%i", s); console.log("%i", 1e21); console.log("%f|%f|%f", "1.50", 2, "z"); console.log("%f", s); console.log("%f", -0);
  console.log("%j", { a: [1, { b: 2 }], c: "d" }); console.log("%j", undefined); console.log("%j", { toJSON() { return "J"; } }); console.log("%j", s); console.log("%j", () => 1);
  console.log("%O", { a: { b: { c: { d: {} } } } }); console.log("%O|", "str"); console.log("%O", [1, "a"]);
  console.log("%c styled %c", "color: red", "x", "rest"); console.log("a%sb%dc%%d%", "1", 2, 3); console.log("%s%", "x", "y"); console.log("%", 1); console.log("%s %", "x"); console.log("%%%s%%", 5); console.log("%5d", 5); console.log("%a%s", 5, 6);
  console.log(1, "%s", 2); console.log("%sé%s", "ü", "日"); console.log("日%s本", 1); console.log("%s", ""); console.log("", 1); console.log("%s"); console.log("%%"); console.log("%%", 1); console.log("%%%", 1); console.log("%s%%", 1); console.log("%%s", 1); console.log("%d%%", 45.5);
  const c = { k: 1 }; c.self = c; try { console.log("%j", c); } catch (e) { console.log(e.name); } console.log("%s", c);
  const f = JSON.parse('["%s and %d", "%j"]'); console.log(f[0], new K(), "5"); console.log(f[1], { toJSON() { return [1]; } });
  log("%s-%s", "a", "b"); log("%s"); log();
  console.log("%s", [new K(), { a: { b: 1 } }]); console.log("%s", new Set([1, "a"])); console.log("%s", [["a", "b"], { a: [1] }]); console.log("%s", Object.create(null)); console.log("%s", { a: "x".repeat(80), b: [1, 2, 3], c: "y".repeat(20) });
  console.log("%s", "a", "%s", "b"); console.log("%i", null); console.log("%i", [7, 8]); console.log("%f", "abc"); console.log("%f", { toString() { return "3.25x"; } });
}
{
  const T = Symbol.toStringTag;
  class A { x = 1; get [T]() { return "Tagged"; } } class B { x = 1; } class C { static y = 1; static get [T]() { return "R"; } }
  const deep = v => ({ a: { b: { c: v } } });
  const nul = Object.create(null); nul.q = 1; const nt = Object.create(null); nt.q = 1; Object.defineProperty(nt, T, { value: "NT" });
  const own = { x: 1 }; Object.defineProperty(own, T, { value: "Own" }); const f = () => 1; f.z = 1; const g = () => 1; Object.defineProperty(g, T, { value: "G" });
  const m = new Map([[1, 2]]); m.zz = "MM"; const m2 = new Map([[1, 2]]); Object.defineProperty(m2, T, { value: "M2" }); const arr = [1, 2]; Object.defineProperty(arr, T, { value: "Arr" });
  const se = new Set([1]); Object.defineProperty(se, T, { value: "Set" }); 
  for (const v of [new A(), new B(), C, nul, nt, own, f, g, m, m2, arr, se, [1], new Error("x") && { name: 1 }, function* () {}, async () => 1, class {}, new Uint8Array(2), /a/g]) {
    console.log(v); console.log(deep(v)); console.log("%s", [v]);
  }
  const e2 = new Error("boom"); e2.stack = "Error: boom"; e2.extra = 1; console.log(e2); console.log(deep(e2)); console.log("%s", [e2]);
  class N { constructor() { this.a = 1; } get [T]() { return "N"; } } console.log(new N(), new (class extends N {})(), new (class Z extends N {})());
  const ag = async () => 1; Object.defineProperty(ag, T, { value: "AG" }); console.log(ag, [ag]);
  console.log(class { static get [T]() { return "Anon"; } }, Object.assign(() => 1, { [T]: "vis" }));
  class Th { get [T]() { throw new TypeError("no tag"); } } try { console.log(new Th()); } catch (e) { console.log(e.message); } try { console.log(1, [new Th()]); } catch (e) { console.log(e.message); }
  class Th2 { static get [T]() { throw new TypeError("no static tag"); } } try { console.log(Th2); } catch (e) { console.log(e.message); }
}
{
  class E2 extends Error { constructor(m) { super(m); this.name = "E2"; } }
  class E3 extends Error { toString() { return "mine"; } }
  for (const e of [new Error("m"), new E2("m"), new TypeError("t"), new E3("x")]) { const t = JSON.stringify; }
  console.log("%s", new E3("x"));
  class D { get [Symbol.toStringTag]() { return "Dee"; } } console.log("%s", new D()); 
  class S1 { static get [Symbol.toStringTag]() { return "R"; } } class S2 extends S1 {} class S3 { static [Symbol.toStringTag] = "S3"; } class S4 { static [Symbol.toStringTag] = "Function"; }
  console.log(S1, S2, S3, S4, [S1], { S2 });
  const f = () => 1; f[Symbol.toStringTag] = "T"; console.log(f);
}
