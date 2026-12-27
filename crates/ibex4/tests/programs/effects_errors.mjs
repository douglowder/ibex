// Errors whose class has getters for what their text is made from.
// Reads what such code changes before and after each operation, in the module's own code and in functions.
let calls = 0;
const state = { n: 0 }, rows = [], log = [];
const kind = (r) => typeof r === "object" && r !== null ? JSON.stringify(r) : String(r);
const tell = (f, name) => { try { f(); } catch (e) { rows.push(name + ": " + e.name); } };

class E extends Error { get message() { calls++; state.n++; return "m"; } } class N extends TypeError { get name() { calls++; state.n++; return "N"; } }
const e = new E(), n = new N("said"), given = new Error("x"); Object.defineProperty(given, "message", { get() { calls++; state.n++; return "given"; } });
function t0() { const a = calls, b = state.n;  const r = String(e); rows.push(["String(e)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t1() { const a = calls, b = state.n;  const r = `${e}`; rows.push(["`${e}`", calls - a, state.n - b, kind(r)].join(" | ")); }
function t2() { const a = calls, b = state.n;  const r = e + ""; rows.push(["e + \"\"", calls - a, state.n - b, kind(r)].join(" | ")); }
function t3() { const a = calls, b = state.n;  const r = "" + n; rows.push(["\"\" + n", calls - a, state.n - b, kind(r)].join(" | ")); }
function t4() { const a = calls, b = state.n;  const r = [e, 1].join(); rows.push(["[e, 1].join()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t5() { const a = calls, b = state.n;  const r = [[e]].toString(); rows.push(["[[e]].toString()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t6() { const a = calls, b = state.n;  const r = e.toString(); rows.push(["e.toString()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t7() { const a = calls, b = state.n;  const r = n.toString(); rows.push(["n.toString()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t8() { const a = calls, b = state.n;  const r = String(n); rows.push(["String(n)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t9() { const a = calls, b = state.n;  const r = String(given); rows.push(["String(given)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t10() { const a = calls, b = state.n;  const r = e == "Error: m"; rows.push(["e == \"Error: m\"", calls - a, state.n - b, kind(r)].join(" | ")); }
function t11() { const a = calls, b = state.n;  const r = "a".concat(e); rows.push(["\"a\".concat(e)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t12() { const a = calls, b = state.n;  const r = e.message; rows.push(["e.message", calls - a, state.n - b, kind(r)].join(" | ")); }
function t13() { const a = calls, b = state.n;  const r = n.name; rows.push(["n.name", calls - a, state.n - b, kind(r)].join(" | ")); }
function t14() { const a = calls, b = state.n;  const r = ({})[e]; rows.push(["({})[e]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t15() { const a = calls, b = state.n;  const r = e instanceof Error; rows.push(["e instanceof Error", calls - a, state.n - b, kind(r)].join(" | ")); }
function t16() { const a = calls, b = state.n;  const r = JSON.stringify(e); rows.push(["JSON.stringify(e)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t17() { const a = calls, b = state.n;  const r = JSON.stringify({ ...e }); rows.push(["JSON.stringify({ ...e })", calls - a, state.n - b, kind(r)].join(" | ")); }
function t18() { const a = calls, b = state.n;  const r = new Error(e).message; rows.push(["new Error(e).message", calls - a, state.n - b, kind(r)].join(" | ")); }
function t19() { const a = calls, b = state.n;  const r = Object.keys(e); rows.push(["Object.keys(e)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t20() { const a = calls, b = state.n;  const r = "Error: m".includes(e); rows.push(["\"Error: m\".includes(e)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t21() { const a = calls, b = state.n;  const r = Object.fromEntries([[n, 1]]); rows.push(["Object.fromEntries([[n, 1]])", calls - a, state.n - b, kind(r)].join(" | ")); }
for (const [f, name] of [[t0, "t0"], [t1, "t1"], [t2, "t2"], [t3, "t3"], [t4, "t4"], [t5, "t5"], [t6, "t6"], [t7, "t7"], [t8, "t8"], [t9, "t9"], [t10, "t10"], [t11, "t11"], [t12, "t12"], [t13, "t13"], [t14, "t14"], [t15, "t15"], [t16, "t16"], [t17, "t17"], [t18, "t18"], [t19, "t19"], [t20, "t20"], [t21, "t21"]]) { tell(f, name); tell(f, name); }
try { const a = calls, b = state.n;  const r = String(e); log.push([0, calls - a, state.n - b].join()); } catch (e) { log.push(0 + " " + e.name); }
try { const a = calls, b = state.n;  const r = `${e}`; log.push([1, calls - a, state.n - b].join()); } catch (e) { log.push(1 + " " + e.name); }
try { const a = calls, b = state.n;  const r = e + ""; log.push([2, calls - a, state.n - b].join()); } catch (e) { log.push(2 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "" + n; log.push([3, calls - a, state.n - b].join()); } catch (e) { log.push(3 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [e, 1].join(); log.push([4, calls - a, state.n - b].join()); } catch (e) { log.push(4 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [[e]].toString(); log.push([5, calls - a, state.n - b].join()); } catch (e) { log.push(5 + " " + e.name); }
try { const a = calls, b = state.n;  const r = e.toString(); log.push([6, calls - a, state.n - b].join()); } catch (e) { log.push(6 + " " + e.name); }
try { const a = calls, b = state.n;  const r = n.toString(); log.push([7, calls - a, state.n - b].join()); } catch (e) { log.push(7 + " " + e.name); }
try { const a = calls, b = state.n;  const r = String(n); log.push([8, calls - a, state.n - b].join()); } catch (e) { log.push(8 + " " + e.name); }
try { const a = calls, b = state.n;  const r = String(given); log.push([9, calls - a, state.n - b].join()); } catch (e) { log.push(9 + " " + e.name); }
try { const a = calls, b = state.n;  const r = e == "Error: m"; log.push([10, calls - a, state.n - b].join()); } catch (e) { log.push(10 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a".concat(e); log.push([11, calls - a, state.n - b].join()); } catch (e) { log.push(11 + " " + e.name); }
try { const a = calls, b = state.n;  const r = e.message; log.push([12, calls - a, state.n - b].join()); } catch (e) { log.push(12 + " " + e.name); }
try { const a = calls, b = state.n;  const r = n.name; log.push([13, calls - a, state.n - b].join()); } catch (e) { log.push(13 + " " + e.name); }
try { const a = calls, b = state.n;  const r = ({})[e]; log.push([14, calls - a, state.n - b].join()); } catch (e) { log.push(14 + " " + e.name); }
try { const a = calls, b = state.n;  const r = e instanceof Error; log.push([15, calls - a, state.n - b].join()); } catch (e) { log.push(15 + " " + e.name); }
try { const a = calls, b = state.n;  const r = JSON.stringify(e); log.push([16, calls - a, state.n - b].join()); } catch (e) { log.push(16 + " " + e.name); }
try { const a = calls, b = state.n;  const r = JSON.stringify({ ...e }); log.push([17, calls - a, state.n - b].join()); } catch (e) { log.push(17 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new Error(e).message; log.push([18, calls - a, state.n - b].join()); } catch (e) { log.push(18 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.keys(e); log.push([19, calls - a, state.n - b].join()); } catch (e) { log.push(19 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "Error: m".includes(e); log.push([20, calls - a, state.n - b].join()); } catch (e) { log.push(20 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.fromEntries([[n, 1]]); log.push([21, calls - a, state.n - b].join()); } catch (e) { log.push(21 + " " + e.name); }
console.log(rows.join("\n"));
console.log(log.join("; "));
console.log(calls, state.n);
