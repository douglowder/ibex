// Getters and setters that built-in functions and syntax run.
// Reads what such code changes before and after each operation, in the module's own code and in functions.
let calls = 0;
const state = { n: 0 }, rows = [], log = [];
const kind = (r) => typeof r === "object" && r !== null ? JSON.stringify(r) : String(r);
const tell = (f, name) => { try { f(); } catch (e) { rows.push(name + ": " + e.name); } };

const key = ["x", "y"][rows.length], num = [6, 5][rows.length];
const p = { get x() { calls++; state.n++; return 7; }, y: 1 }, q = { get 6() { calls++; state.n++; return "six"; }, set 5(v) { calls++; state.n++; } }, s = Symbol("s");
class A { get x() { calls++; state.n++; return 1; } set x(v) { calls++; state.n++; } static get z() { calls++; state.n++; return 2; } #h() { calls++; state.n++; return 3; } get #g() { calls++; state.n++; return 4; } hidden() { return this.#g + this.#h(); } get [s]() { calls++; state.n++; return 5; } }
class B extends A { up() { return super.x; } } const o = new A(), b = new B(), plain = { x: 1, y: 2 };
const way = { get value() { calls++; state.n++; return 1; }, get enumerable() { calls++; state.n++; return true; } }, list = { length: 1, get 0() { calls++; state.n++; return "el"; } }, long = { get length() { calls++; state.n++; return 2; } };
const both = [p, plain], pick = (i) => both[i % 2];
function t0() { const a = calls, b = state.n;  const r = p.x; rows.push(["p.x", calls - a, state.n - b, kind(r)].join(" | ")); }
function t1() { const a = calls, b = state.n;  const r = p["x"]; rows.push(["p[\"x\"]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t2() { const a = calls, b = state.n;  const r = p[key]; rows.push(["p[key]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t3() { const a = calls, b = state.n;  const r = q[num]; rows.push(["q[num]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t4() { const a = calls, b = state.n;  const r = q[num - 0]; rows.push(["q[num - 0]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t5() { const a = calls, b = state.n; q[num - 1] = 1; const r = 0; rows.push(["q[num - 1] = 1; 0", calls - a, state.n - b, kind(r)].join(" | ")); }
function t6() { const a = calls, b = state.n;  const r = p?.x; rows.push(["p?.x", calls - a, state.n - b, kind(r)].join(" | ")); }
function t7() { const a = calls, b = state.n;  const r = o.x; rows.push(["o.x", calls - a, state.n - b, kind(r)].join(" | ")); }
function t8() { const a = calls, b = state.n;  const r = b.up(); rows.push(["b.up()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t9() { const a = calls, b = state.n; o.x = 1; const r = 0; rows.push(["o.x = 1; 0", calls - a, state.n - b, kind(r)].join(" | ")); }
function t10() { const a = calls, b = state.n; o.x += 1; const r = 0; rows.push(["o.x += 1; 0", calls - a, state.n - b, kind(r)].join(" | ")); }
function t11() { const a = calls, b = state.n; o.x++; const r = 0; rows.push(["o.x++; 0", calls - a, state.n - b, kind(r)].join(" | ")); }
function t12() { const a = calls, b = state.n; o.x ??= 1; const r = 0; rows.push(["o.x ??= 1; 0", calls - a, state.n - b, kind(r)].join(" | ")); }
function t13() { const a = calls, b = state.n;  const r = A.z; rows.push(["A.z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t14() { const a = calls, b = state.n;  const r = o.hidden(); rows.push(["o.hidden()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t15() { const a = calls, b = state.n;  const r = o[s]; rows.push(["o[s]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t16() { const a = calls, b = state.n;  const r = Object.keys(p); rows.push(["Object.keys(p)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t17() { const a = calls, b = state.n;  const r = Object.values(p); rows.push(["Object.values(p)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t18() { const a = calls, b = state.n;  const r = Object.entries(p); rows.push(["Object.entries(p)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t19() { const a = calls, b = state.n;  const r = Object.values(pick(rows.length)); rows.push(["Object.values(pick(rows.length))", calls - a, state.n - b, kind(r)].join(" | ")); }
function t20() { const a = calls, b = state.n;  const r = Object.entries(pick(rows.length)).length; rows.push(["Object.entries(pick(rows.length)).length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t21() { const a = calls, b = state.n;  const r = Object.values(o); rows.push(["Object.values(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t22() { const a = calls, b = state.n;  const r = Object.assign({}, p); rows.push(["Object.assign({}, p)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t23() { const a = calls, b = state.n;  const r = Object.assign(o, { x: 5 }); rows.push(["Object.assign(o, { x: 5 })", calls - a, state.n - b, kind(r)].join(" | ")); }
function t24() { const a = calls, b = state.n;  const r = ({ ...p }); rows.push(["({ ...p })", calls - a, state.n - b, kind(r)].join(" | ")); }
function t25() { const a = calls, b = state.n;  const r = ({ z: 1, ...p, y: 3 }); rows.push(["({ z: 1, ...p, y: 3 })", calls - a, state.n - b, kind(r)].join(" | ")); }
function t26() { const a = calls, b = state.n;  const r = JSON.stringify(p); rows.push(["JSON.stringify(p)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t27() { const a = calls, b = state.n;  const r = JSON.stringify([p, p]); rows.push(["JSON.stringify([p, p])", calls - a, state.n - b, kind(r)].join(" | ")); }
function t28() { const a = calls, b = state.n; const { x } = p; const r = x; rows.push(["const { x } = p; x", calls - a, state.n - b, kind(r)].join(" | ")); }
function t29() { const a = calls, b = state.n; const { y, ...rest } = p; const r = rest; rows.push(["const { y, ...rest } = p; rest", calls - a, state.n - b, kind(r)].join(" | ")); }
function t30() { const a = calls, b = state.n; const { [key]: z } = p; const r = z; rows.push(["const { [key]: z } = p; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t31() { const a = calls, b = state.n; let z = 0; for (const k in p) z += p[k]; const r = z; rows.push(["let z = 0; for (const k in p) z += p[k]; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t32() { const a = calls, b = state.n; let z = 0; for (const [k, v] of Object.entries(p)) z += v; const r = z; rows.push(["let z = 0; for (const [k, v] of Object.entries(p)) z += v; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t33() { const a = calls, b = state.n; let z = 0; for (const v of Object.values(p)) z += v; const r = z; rows.push(["let z = 0; for (const v of Object.values(p)) z += v; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t34() { const a = calls, b = state.n;  const r = "x" in p; rows.push(["\"x\" in p", calls - a, state.n - b, kind(r)].join(" | ")); }
function t35() { const a = calls, b = state.n;  const r = p.hasOwnProperty("x"); rows.push(["p.hasOwnProperty(\"x\")", calls - a, state.n - b, kind(r)].join(" | ")); }
function t36() { const a = calls, b = state.n;  const r = Object.hasOwn(p, "x"); rows.push(["Object.hasOwn(p, \"x\")", calls - a, state.n - b, kind(r)].join(" | ")); }
function t37() { const a = calls, b = state.n;  const r = Object.fromEntries(Object.entries(p)); rows.push(["Object.fromEntries(Object.entries(p))", calls - a, state.n - b, kind(r)].join(" | ")); }
function t38() { const a = calls, b = state.n;  const r = Object.entries(p).map(([k, v]) => k + v); rows.push(["Object.entries(p).map(([k, v]) => k + v)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t39() { const a = calls, b = state.n;  const r = Object.entries(p).length; rows.push(["Object.entries(p).length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t40() { const a = calls, b = state.n;  const r = Object.values(p).length; rows.push(["Object.values(p).length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t41() { const a = calls, b = state.n;  const r = Object.values(p).includes(7); rows.push(["Object.values(p).includes(7)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t42() { const a = calls, b = state.n;  const r = Object.keys(p).length; rows.push(["Object.keys(p).length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t43() { const a = calls, b = state.n;  const r = Object.defineProperty({}, "a", way); rows.push(["Object.defineProperty({}, \"a\", way)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t44() { const a = calls, b = state.n;  const r = Object.defineProperties({}, { a: way, b: way }); rows.push(["Object.defineProperties({}, { a: way, b: way })", calls - a, state.n - b, kind(r)].join(" | ")); }
function t45() { const a = calls, b = state.n;  const r = Object.groupBy([p], (v) => v.x); rows.push(["Object.groupBy([p], (v) => v.x)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t46() { const a = calls, b = state.n;  const r = Array.from(list); rows.push(["Array.from(list)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t47() { const a = calls, b = state.n;  const r = Array.from(long).length; rows.push(["Array.from(long).length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t48() { const a = calls, b = state.n;  const r = [p, plain].map((v) => v.x); rows.push(["[p, plain].map((v) => v.x)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t49() { const a = calls, b = state.n;  const r = [p].find((v) => v.x === 7) === p; rows.push(["[p].find((v) => v.x === 7) === p", calls - a, state.n - b, kind(r)].join(" | ")); }
function t50() { const a = calls, b = state.n;  const r = Math.max(p.x, 1); rows.push(["Math.max(p.x, 1)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t51() { const a = calls, b = state.n;  const r = new Set([p.x, p.x]).size; rows.push(["new Set([p.x, p.x]).size", calls - a, state.n - b, kind(r)].join(" | ")); }
function t52() { const a = calls, b = state.n;  const r = structuredClone({ a: p.x }); rows.push(["structuredClone({ a: p.x })", calls - a, state.n - b, kind(r)].join(" | ")); }
function t53() { const a = calls, b = state.n;  const r = [p.x, p.x]; rows.push(["[p.x, p.x]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t54() { const a = calls, b = state.n;  const r = p.x + p.x; rows.push(["p.x + p.x", calls - a, state.n - b, kind(r)].join(" | ")); }
function t55() { const a = calls, b = state.n;  const r = p.x === p.x; rows.push(["p.x === p.x", calls - a, state.n - b, kind(r)].join(" | ")); }
function t56() { const a = calls, b = state.n;  const r = `${p.x}`; rows.push(["`${p.x}`", calls - a, state.n - b, kind(r)].join(" | ")); }
function t57() { const a = calls, b = state.n;  const r = Object.is(p.x, 7); rows.push(["Object.is(p.x, 7)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t58() { const a = calls, b = state.n;  const r = [...Object.values(p)]; rows.push(["[...Object.values(p)]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t59() { const a = calls, b = state.n;  const r = Object.getOwnPropertySymbols(o); rows.push(["Object.getOwnPropertySymbols(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t60() { const a = calls, b = state.n;  const r = delete p.nothing; rows.push(["delete p.nothing", calls - a, state.n - b, kind(r)].join(" | ")); }
function t61() { const a = calls, b = state.n;  const r = Object.isFrozen(p); rows.push(["Object.isFrozen(p)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t62() { const a = calls, b = state.n;  const r = o.propertyIsEnumerable("x"); rows.push(["o.propertyIsEnumerable(\"x\")", calls - a, state.n - b, kind(r)].join(" | ")); }
function t63() { const a = calls, b = state.n;  const r = Object.getPrototypeOf(b) === B.prototype; rows.push(["Object.getPrototypeOf(b) === B.prototype", calls - a, state.n - b, kind(r)].join(" | ")); }
for (const [f, name] of [[t0, "t0"], [t1, "t1"], [t2, "t2"], [t3, "t3"], [t4, "t4"], [t5, "t5"], [t6, "t6"], [t7, "t7"], [t8, "t8"], [t9, "t9"], [t10, "t10"], [t11, "t11"], [t12, "t12"], [t13, "t13"], [t14, "t14"], [t15, "t15"], [t16, "t16"], [t17, "t17"], [t18, "t18"], [t19, "t19"], [t20, "t20"], [t21, "t21"], [t22, "t22"], [t23, "t23"], [t24, "t24"], [t25, "t25"], [t26, "t26"], [t27, "t27"], [t28, "t28"], [t29, "t29"], [t30, "t30"], [t31, "t31"], [t32, "t32"], [t33, "t33"], [t34, "t34"], [t35, "t35"], [t36, "t36"], [t37, "t37"], [t38, "t38"], [t39, "t39"], [t40, "t40"], [t41, "t41"], [t42, "t42"], [t43, "t43"], [t44, "t44"], [t45, "t45"], [t46, "t46"], [t47, "t47"], [t48, "t48"], [t49, "t49"], [t50, "t50"], [t51, "t51"], [t52, "t52"], [t53, "t53"], [t54, "t54"], [t55, "t55"], [t56, "t56"], [t57, "t57"], [t58, "t58"], [t59, "t59"], [t60, "t60"], [t61, "t61"], [t62, "t62"], [t63, "t63"]]) { tell(f, name); tell(f, name); }
try { const a = calls, b = state.n;  const r = p.x; log.push([0, calls - a, state.n - b].join()); } catch (e) { log.push(0 + " " + e.name); }
try { const a = calls, b = state.n;  const r = p["x"]; log.push([1, calls - a, state.n - b].join()); } catch (e) { log.push(1 + " " + e.name); }
try { const a = calls, b = state.n;  const r = p[key]; log.push([2, calls - a, state.n - b].join()); } catch (e) { log.push(2 + " " + e.name); }
try { const a = calls, b = state.n;  const r = q[num]; log.push([3, calls - a, state.n - b].join()); } catch (e) { log.push(3 + " " + e.name); }
try { const a = calls, b = state.n;  const r = q[num - 0]; log.push([4, calls - a, state.n - b].join()); } catch (e) { log.push(4 + " " + e.name); }
try { const a = calls, b = state.n; q[num - 1] = 1; const r = 0; log.push([5, calls - a, state.n - b].join()); } catch (e) { log.push(5 + " " + e.name); }
try { const a = calls, b = state.n;  const r = p?.x; log.push([6, calls - a, state.n - b].join()); } catch (e) { log.push(6 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o.x; log.push([7, calls - a, state.n - b].join()); } catch (e) { log.push(7 + " " + e.name); }
try { const a = calls, b = state.n;  const r = b.up(); log.push([8, calls - a, state.n - b].join()); } catch (e) { log.push(8 + " " + e.name); }
try { const a = calls, b = state.n; o.x = 1; const r = 0; log.push([9, calls - a, state.n - b].join()); } catch (e) { log.push(9 + " " + e.name); }
try { const a = calls, b = state.n; o.x += 1; const r = 0; log.push([10, calls - a, state.n - b].join()); } catch (e) { log.push(10 + " " + e.name); }
try { const a = calls, b = state.n; o.x++; const r = 0; log.push([11, calls - a, state.n - b].join()); } catch (e) { log.push(11 + " " + e.name); }
try { const a = calls, b = state.n; o.x ??= 1; const r = 0; log.push([12, calls - a, state.n - b].join()); } catch (e) { log.push(12 + " " + e.name); }
try { const a = calls, b = state.n;  const r = A.z; log.push([13, calls - a, state.n - b].join()); } catch (e) { log.push(13 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o.hidden(); log.push([14, calls - a, state.n - b].join()); } catch (e) { log.push(14 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o[s]; log.push([15, calls - a, state.n - b].join()); } catch (e) { log.push(15 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.keys(p); log.push([16, calls - a, state.n - b].join()); } catch (e) { log.push(16 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.values(p); log.push([17, calls - a, state.n - b].join()); } catch (e) { log.push(17 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.entries(p); log.push([18, calls - a, state.n - b].join()); } catch (e) { log.push(18 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.values(pick(rows.length)); log.push([19, calls - a, state.n - b].join()); } catch (e) { log.push(19 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.entries(pick(rows.length)).length; log.push([20, calls - a, state.n - b].join()); } catch (e) { log.push(20 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.values(o); log.push([21, calls - a, state.n - b].join()); } catch (e) { log.push(21 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.assign({}, p); log.push([22, calls - a, state.n - b].join()); } catch (e) { log.push(22 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.assign(o, { x: 5 }); log.push([23, calls - a, state.n - b].join()); } catch (e) { log.push(23 + " " + e.name); }
try { const a = calls, b = state.n;  const r = ({ ...p }); log.push([24, calls - a, state.n - b].join()); } catch (e) { log.push(24 + " " + e.name); }
try { const a = calls, b = state.n;  const r = ({ z: 1, ...p, y: 3 }); log.push([25, calls - a, state.n - b].join()); } catch (e) { log.push(25 + " " + e.name); }
try { const a = calls, b = state.n;  const r = JSON.stringify(p); log.push([26, calls - a, state.n - b].join()); } catch (e) { log.push(26 + " " + e.name); }
try { const a = calls, b = state.n;  const r = JSON.stringify([p, p]); log.push([27, calls - a, state.n - b].join()); } catch (e) { log.push(27 + " " + e.name); }
try { const a = calls, b = state.n; const { x } = p; const r = x; log.push([28, calls - a, state.n - b].join()); } catch (e) { log.push(28 + " " + e.name); }
try { const a = calls, b = state.n; const { y, ...rest } = p; const r = rest; log.push([29, calls - a, state.n - b].join()); } catch (e) { log.push(29 + " " + e.name); }
try { const a = calls, b = state.n; const { [key]: z } = p; const r = z; log.push([30, calls - a, state.n - b].join()); } catch (e) { log.push(30 + " " + e.name); }
try { const a = calls, b = state.n; let z = 0; for (const k in p) z += p[k]; const r = z; log.push([31, calls - a, state.n - b].join()); } catch (e) { log.push(31 + " " + e.name); }
try { const a = calls, b = state.n; let z = 0; for (const [k, v] of Object.entries(p)) z += v; const r = z; log.push([32, calls - a, state.n - b].join()); } catch (e) { log.push(32 + " " + e.name); }
try { const a = calls, b = state.n; let z = 0; for (const v of Object.values(p)) z += v; const r = z; log.push([33, calls - a, state.n - b].join()); } catch (e) { log.push(33 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "x" in p; log.push([34, calls - a, state.n - b].join()); } catch (e) { log.push(34 + " " + e.name); }
try { const a = calls, b = state.n;  const r = p.hasOwnProperty("x"); log.push([35, calls - a, state.n - b].join()); } catch (e) { log.push(35 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.hasOwn(p, "x"); log.push([36, calls - a, state.n - b].join()); } catch (e) { log.push(36 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.fromEntries(Object.entries(p)); log.push([37, calls - a, state.n - b].join()); } catch (e) { log.push(37 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.entries(p).map(([k, v]) => k + v); log.push([38, calls - a, state.n - b].join()); } catch (e) { log.push(38 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.entries(p).length; log.push([39, calls - a, state.n - b].join()); } catch (e) { log.push(39 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.values(p).length; log.push([40, calls - a, state.n - b].join()); } catch (e) { log.push(40 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.values(p).includes(7); log.push([41, calls - a, state.n - b].join()); } catch (e) { log.push(41 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.keys(p).length; log.push([42, calls - a, state.n - b].join()); } catch (e) { log.push(42 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.defineProperty({}, "a", way); log.push([43, calls - a, state.n - b].join()); } catch (e) { log.push(43 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.defineProperties({}, { a: way, b: way }); log.push([44, calls - a, state.n - b].join()); } catch (e) { log.push(44 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.groupBy([p], (v) => v.x); log.push([45, calls - a, state.n - b].join()); } catch (e) { log.push(45 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Array.from(list); log.push([46, calls - a, state.n - b].join()); } catch (e) { log.push(46 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Array.from(long).length; log.push([47, calls - a, state.n - b].join()); } catch (e) { log.push(47 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [p, plain].map((v) => v.x); log.push([48, calls - a, state.n - b].join()); } catch (e) { log.push(48 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [p].find((v) => v.x === 7) === p; log.push([49, calls - a, state.n - b].join()); } catch (e) { log.push(49 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Math.max(p.x, 1); log.push([50, calls - a, state.n - b].join()); } catch (e) { log.push(50 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new Set([p.x, p.x]).size; log.push([51, calls - a, state.n - b].join()); } catch (e) { log.push(51 + " " + e.name); }
try { const a = calls, b = state.n;  const r = structuredClone({ a: p.x }); log.push([52, calls - a, state.n - b].join()); } catch (e) { log.push(52 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [p.x, p.x]; log.push([53, calls - a, state.n - b].join()); } catch (e) { log.push(53 + " " + e.name); }
try { const a = calls, b = state.n;  const r = p.x + p.x; log.push([54, calls - a, state.n - b].join()); } catch (e) { log.push(54 + " " + e.name); }
try { const a = calls, b = state.n;  const r = p.x === p.x; log.push([55, calls - a, state.n - b].join()); } catch (e) { log.push(55 + " " + e.name); }
try { const a = calls, b = state.n;  const r = `${p.x}`; log.push([56, calls - a, state.n - b].join()); } catch (e) { log.push(56 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.is(p.x, 7); log.push([57, calls - a, state.n - b].join()); } catch (e) { log.push(57 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [...Object.values(p)]; log.push([58, calls - a, state.n - b].join()); } catch (e) { log.push(58 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.getOwnPropertySymbols(o); log.push([59, calls - a, state.n - b].join()); } catch (e) { log.push(59 + " " + e.name); }
try { const a = calls, b = state.n;  const r = delete p.nothing; log.push([60, calls - a, state.n - b].join()); } catch (e) { log.push(60 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.isFrozen(p); log.push([61, calls - a, state.n - b].join()); } catch (e) { log.push(61 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o.propertyIsEnumerable("x"); log.push([62, calls - a, state.n - b].join()); } catch (e) { log.push(62 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.getPrototypeOf(b) === B.prototype; log.push([63, calls - a, state.n - b].join()); } catch (e) { log.push(63 + " " + e.name); }
console.log(rows.join("\n"));
console.log(log.join("; "));
console.log(calls, state.n);
