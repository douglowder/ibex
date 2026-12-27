// Generators and iterators of the program that built-in functions and syntax run.
// Reads what such code changes before and after each operation, in the module's own code and in functions.
let calls = 0;
const state = { n: 0 }, rows = [], log = [];
const kind = (r) => typeof r === "object" && r !== null ? JSON.stringify(r) : String(r);
const tell = (f, name) => { try { f(); } catch (e) { rows.push(name + ": " + e.name); } };

function* it() { calls++; state.n++; yield 1; calls++; state.n++; yield 2; calls++; state.n++; } function* pairs() { calls++; state.n++; yield ["a", 1]; calls++; state.n++; yield ["b", 2]; } function* objects() { calls++; state.n++; yield state; } function* over() { yield 0; yield* it(); }
const own = { [Symbol.iterator]() { calls++; state.n++; let i = 0; return { next() { calls++; state.n++; return i < 2 ? { done: false, value: i++ } : { done: true, value: undefined }; }, return() { calls++; state.n++; return {}; } }; } };
const sum = (...xs) => xs.reduce((a, b) => a + b, 0), either = (i) => i % 2 ? [1, 2] : it();
function t0() { const a = calls, b = state.n;  const r = [...it()]; rows.push(["[...it()]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t1() { const a = calls, b = state.n;  const r = [0, ...it(), 3, ...own]; rows.push(["[0, ...it(), 3, ...own]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t2() { const a = calls, b = state.n;  const r = Array.from(it()); rows.push(["Array.from(it())", calls - a, state.n - b, kind(r)].join(" | ")); }
function t3() { const a = calls, b = state.n;  const r = Array.from(own); rows.push(["Array.from(own)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t4() { const a = calls, b = state.n;  const r = Array.from(it(), (x) => x * 2); rows.push(["Array.from(it(), (x) => x * 2)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t5() { const a = calls, b = state.n;  const r = [...new Set(it())]; rows.push(["[...new Set(it())]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t6() { const a = calls, b = state.n;  const r = new Set(own).size; rows.push(["new Set(own).size", calls - a, state.n - b, kind(r)].join(" | ")); }
function t7() { const a = calls, b = state.n;  const r = [...new Map(pairs())]; rows.push(["[...new Map(pairs())]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t8() { const a = calls, b = state.n;  const r = new Map(pairs()).get('b'); rows.push(["new Map(pairs()).get('b')", calls - a, state.n - b, kind(r)].join(" | ")); }
function t9() { const a = calls, b = state.n;  const r = Object.fromEntries(pairs()); rows.push(["Object.fromEntries(pairs())", calls - a, state.n - b, kind(r)].join(" | ")); }
function t10() { const a = calls, b = state.n; let z = 0; for (const x of it()) z += x; const r = z; rows.push(["let z = 0; for (const x of it()) z += x; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t11() { const a = calls, b = state.n; let z = 0; for (const x of own) z += x; const r = z; rows.push(["let z = 0; for (const x of own) z += x; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t12() { const a = calls, b = state.n; let z = 0; for (const x of own) { z += 1; break; } const r = z; rows.push(["let z = 0; for (const x of own) { z += 1; break; } z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t13() { const a = calls, b = state.n; let z = 0; for (const x of either(rows.length)) z += x; const r = z; rows.push(["let z = 0; for (const x of either(rows.length)) z += x; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t14() { const a = calls, b = state.n; const [x] = it(); const r = x; rows.push(["const [x] = it(); x", calls - a, state.n - b, kind(r)].join(" | ")); }
function t15() { const a = calls, b = state.n; const [x] = own; const r = x; rows.push(["const [x] = own; x", calls - a, state.n - b, kind(r)].join(" | ")); }
function t16() { const a = calls, b = state.n; const [x, ...r2] = it(); const r = r2; rows.push(["const [x, ...r2] = it(); r2", calls - a, state.n - b, kind(r)].join(" | ")); }
function t17() { const a = calls, b = state.n; const [, x] = it(); const r = x; rows.push(["const [, x] = it(); x", calls - a, state.n - b, kind(r)].join(" | ")); }
function t18() { const a = calls, b = state.n; const [[k, v]] = pairs(); const r = k + v; rows.push(["const [[k, v]] = pairs(); k + v", calls - a, state.n - b, kind(r)].join(" | ")); }
function t19() { const a = calls, b = state.n;  const r = Math.max(...it()); rows.push(["Math.max(...it())", calls - a, state.n - b, kind(r)].join(" | ")); }
function t20() { const a = calls, b = state.n;  const r = sum(...it()); rows.push(["sum(...it())", calls - a, state.n - b, kind(r)].join(" | ")); }
function t21() { const a = calls, b = state.n;  const r = sum(...own, 1); rows.push(["sum(...own, 1)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t22() { const a = calls, b = state.n; const w = [0]; w.push(...it()); const r = w; rows.push(["const w = [0]; w.push(...it()); w", calls - a, state.n - b, kind(r)].join(" | ")); }
function t23() { const a = calls, b = state.n; const w = []; w.push(...either(rows.length)); const r = w; rows.push(["const w = []; w.push(...either(rows.length)); w", calls - a, state.n - b, kind(r)].join(" | ")); }
function t24() { const a = calls, b = state.n;  const r = [...either(rows.length)].length; rows.push(["[...either(rows.length)].length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t25() { const a = calls, b = state.n;  const r = new Uint8Array(it()); rows.push(["new Uint8Array(it())", calls - a, state.n - b, kind(r)].join(" | ")); }
function t26() { const a = calls, b = state.n;  const r = Uint8Array.from(it()); rows.push(["Uint8Array.from(it())", calls - a, state.n - b, kind(r)].join(" | ")); }
function t27() { const a = calls, b = state.n;  const r = Object.groupBy(it(), (x) => x % 2 ? 'odd' : 'even'); rows.push(["Object.groupBy(it(), (x) => x % 2 ? 'odd' : 'even')", calls - a, state.n - b, kind(r)].join(" | ")); }
function t28() { const a = calls, b = state.n;  const r = Map.groupBy(it(), (x) => x).size; rows.push(["Map.groupBy(it(), (x) => x).size", calls - a, state.n - b, kind(r)].join(" | ")); }
function t29() { const a = calls, b = state.n;  const r = new WeakSet(objects()).has(state); rows.push(["new WeakSet(objects()).has(state)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t30() { const a = calls, b = state.n;  const r = [...over()]; rows.push(["[...over()]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t31() { const a = calls, b = state.n;  const r = it().next(); rows.push(["it().next()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t32() { const a = calls, b = state.n;  const r = it().next().value; rows.push(["it().next().value", calls - a, state.n - b, kind(r)].join(" | ")); }
function t33() { const a = calls, b = state.n;  const r = it().return(5); rows.push(["it().return(5)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t34() { const a = calls, b = state.n; const g = it(); g.next(); g.next(); g.next(); const r = g.next(); rows.push(["const g = it(); g.next(); g.next(); g.next(); g.next()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t35() { const a = calls, b = state.n;  const r = [[1, 2], it()].map((x) => [...x].length); rows.push(["[[1, 2], it()].map((x) => [...x].length)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t36() { const a = calls, b = state.n;  const r = "".concat(...it()); rows.push(["\"\".concat(...it())", calls - a, state.n - b, kind(r)].join(" | ")); }
function t37() { const a = calls, b = state.n;  const r = String.fromCharCode(...it()).length; rows.push(["String.fromCharCode(...it()).length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t38() { const a = calls, b = state.n;  const r = [...[...it()].entries()]; rows.push(["[...[...it()].entries()]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t39() { const a = calls, b = state.n;  const r = [...own].length; rows.push(["[...own].length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t40() { const a = calls, b = state.n;  const r = Array.of(...it()); rows.push(["Array.of(...it())", calls - a, state.n - b, kind(r)].join(" | ")); }
for (const [f, name] of [[t0, "t0"], [t1, "t1"], [t2, "t2"], [t3, "t3"], [t4, "t4"], [t5, "t5"], [t6, "t6"], [t7, "t7"], [t8, "t8"], [t9, "t9"], [t10, "t10"], [t11, "t11"], [t12, "t12"], [t13, "t13"], [t14, "t14"], [t15, "t15"], [t16, "t16"], [t17, "t17"], [t18, "t18"], [t19, "t19"], [t20, "t20"], [t21, "t21"], [t22, "t22"], [t23, "t23"], [t24, "t24"], [t25, "t25"], [t26, "t26"], [t27, "t27"], [t28, "t28"], [t29, "t29"], [t30, "t30"], [t31, "t31"], [t32, "t32"], [t33, "t33"], [t34, "t34"], [t35, "t35"], [t36, "t36"], [t37, "t37"], [t38, "t38"], [t39, "t39"], [t40, "t40"]]) { tell(f, name); tell(f, name); }
try { const a = calls, b = state.n;  const r = [...it()]; log.push([0, calls - a, state.n - b].join()); } catch (e) { log.push(0 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [0, ...it(), 3, ...own]; log.push([1, calls - a, state.n - b].join()); } catch (e) { log.push(1 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Array.from(it()); log.push([2, calls - a, state.n - b].join()); } catch (e) { log.push(2 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Array.from(own); log.push([3, calls - a, state.n - b].join()); } catch (e) { log.push(3 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Array.from(it(), (x) => x * 2); log.push([4, calls - a, state.n - b].join()); } catch (e) { log.push(4 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [...new Set(it())]; log.push([5, calls - a, state.n - b].join()); } catch (e) { log.push(5 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new Set(own).size; log.push([6, calls - a, state.n - b].join()); } catch (e) { log.push(6 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [...new Map(pairs())]; log.push([7, calls - a, state.n - b].join()); } catch (e) { log.push(7 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new Map(pairs()).get('b'); log.push([8, calls - a, state.n - b].join()); } catch (e) { log.push(8 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.fromEntries(pairs()); log.push([9, calls - a, state.n - b].join()); } catch (e) { log.push(9 + " " + e.name); }
try { const a = calls, b = state.n; let z = 0; for (const x of it()) z += x; const r = z; log.push([10, calls - a, state.n - b].join()); } catch (e) { log.push(10 + " " + e.name); }
try { const a = calls, b = state.n; let z = 0; for (const x of own) z += x; const r = z; log.push([11, calls - a, state.n - b].join()); } catch (e) { log.push(11 + " " + e.name); }
try { const a = calls, b = state.n; let z = 0; for (const x of own) { z += 1; break; } const r = z; log.push([12, calls - a, state.n - b].join()); } catch (e) { log.push(12 + " " + e.name); }
try { const a = calls, b = state.n; let z = 0; for (const x of either(rows.length)) z += x; const r = z; log.push([13, calls - a, state.n - b].join()); } catch (e) { log.push(13 + " " + e.name); }
try { const a = calls, b = state.n; const [x] = it(); const r = x; log.push([14, calls - a, state.n - b].join()); } catch (e) { log.push(14 + " " + e.name); }
try { const a = calls, b = state.n; const [x] = own; const r = x; log.push([15, calls - a, state.n - b].join()); } catch (e) { log.push(15 + " " + e.name); }
try { const a = calls, b = state.n; const [x, ...r2] = it(); const r = r2; log.push([16, calls - a, state.n - b].join()); } catch (e) { log.push(16 + " " + e.name); }
try { const a = calls, b = state.n; const [, x] = it(); const r = x; log.push([17, calls - a, state.n - b].join()); } catch (e) { log.push(17 + " " + e.name); }
try { const a = calls, b = state.n; const [[k, v]] = pairs(); const r = k + v; log.push([18, calls - a, state.n - b].join()); } catch (e) { log.push(18 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Math.max(...it()); log.push([19, calls - a, state.n - b].join()); } catch (e) { log.push(19 + " " + e.name); }
try { const a = calls, b = state.n;  const r = sum(...it()); log.push([20, calls - a, state.n - b].join()); } catch (e) { log.push(20 + " " + e.name); }
try { const a = calls, b = state.n;  const r = sum(...own, 1); log.push([21, calls - a, state.n - b].join()); } catch (e) { log.push(21 + " " + e.name); }
try { const a = calls, b = state.n; const w = [0]; w.push(...it()); const r = w; log.push([22, calls - a, state.n - b].join()); } catch (e) { log.push(22 + " " + e.name); }
try { const a = calls, b = state.n; const w = []; w.push(...either(rows.length)); const r = w; log.push([23, calls - a, state.n - b].join()); } catch (e) { log.push(23 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [...either(rows.length)].length; log.push([24, calls - a, state.n - b].join()); } catch (e) { log.push(24 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new Uint8Array(it()); log.push([25, calls - a, state.n - b].join()); } catch (e) { log.push(25 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Uint8Array.from(it()); log.push([26, calls - a, state.n - b].join()); } catch (e) { log.push(26 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.groupBy(it(), (x) => x % 2 ? 'odd' : 'even'); log.push([27, calls - a, state.n - b].join()); } catch (e) { log.push(27 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Map.groupBy(it(), (x) => x).size; log.push([28, calls - a, state.n - b].join()); } catch (e) { log.push(28 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new WeakSet(objects()).has(state); log.push([29, calls - a, state.n - b].join()); } catch (e) { log.push(29 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [...over()]; log.push([30, calls - a, state.n - b].join()); } catch (e) { log.push(30 + " " + e.name); }
try { const a = calls, b = state.n;  const r = it().next(); log.push([31, calls - a, state.n - b].join()); } catch (e) { log.push(31 + " " + e.name); }
try { const a = calls, b = state.n;  const r = it().next().value; log.push([32, calls - a, state.n - b].join()); } catch (e) { log.push(32 + " " + e.name); }
try { const a = calls, b = state.n;  const r = it().return(5); log.push([33, calls - a, state.n - b].join()); } catch (e) { log.push(33 + " " + e.name); }
try { const a = calls, b = state.n; const g = it(); g.next(); g.next(); g.next(); const r = g.next(); log.push([34, calls - a, state.n - b].join()); } catch (e) { log.push(34 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [[1, 2], it()].map((x) => [...x].length); log.push([35, calls - a, state.n - b].join()); } catch (e) { log.push(35 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "".concat(...it()); log.push([36, calls - a, state.n - b].join()); } catch (e) { log.push(36 + " " + e.name); }
try { const a = calls, b = state.n;  const r = String.fromCharCode(...it()).length; log.push([37, calls - a, state.n - b].join()); } catch (e) { log.push(37 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [...[...it()].entries()]; log.push([38, calls - a, state.n - b].join()); } catch (e) { log.push(38 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [...own].length; log.push([39, calls - a, state.n - b].join()); } catch (e) { log.push(39 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Array.of(...it()); log.push([40, calls - a, state.n - b].join()); } catch (e) { log.push(40 + " " + e.name); }
console.log(rows.join("\n"));
console.log(log.join("; "));
console.log(calls, state.n);
