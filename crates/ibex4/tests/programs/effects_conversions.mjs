// Objects made into text and numbers by built-in functions and syntax.
// Reads what such code changes before and after each operation, in the module's own code and in functions.
let calls = 0;
const state = { n: 0 }, rows = [], log = [];
const kind = (r) => typeof r === "object" && r !== null ? JSON.stringify(r) : String(r);
const tell = (f, name) => { try { f(); } catch (e) { rows.push(name + ": " + e.name); } };

const o = { toString() { calls++; state.n++; return "3"; }, valueOf() { calls++; state.n++; return 3; } }, t = { toString() { calls++; state.n++; return "3"; } }, tagged = { get [Symbol.toStringTag]() { calls++; state.n++; return "T"; } };
const rec = { 3: "three" }, arr = [0, 1, 2, 3, 4], ta = new Uint8Array(4), re = /3/g; const maybe = (i) => i % 2 ? 3 : o;
function t0() { const a = calls, b = state.n;  const r = `${o}`; rows.push(["`${o}`", calls - a, state.n - b, kind(r)].join(" | ")); }
function t1() { const a = calls, b = state.n;  const r = `a${t}b${o}`; rows.push(["`a${t}b${o}`", calls - a, state.n - b, kind(r)].join(" | ")); }
function t2() { const a = calls, b = state.n;  const r = o + ""; rows.push(["o + \"\"", calls - a, state.n - b, kind(r)].join(" | ")); }
function t3() { const a = calls, b = state.n;  const r = "" + t; rows.push(["\"\" + t", calls - a, state.n - b, kind(r)].join(" | ")); }
function t4() { const a = calls, b = state.n;  const r = o + 1; rows.push(["o + 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t5() { const a = calls, b = state.n;  const r = o - 1; rows.push(["o - 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t6() { const a = calls, b = state.n;  const r = -o; rows.push(["-o", calls - a, state.n - b, kind(r)].join(" | ")); }
function t7() { const a = calls, b = state.n;  const r = +o; rows.push(["+o", calls - a, state.n - b, kind(r)].join(" | ")); }
function t8() { const a = calls, b = state.n;  const r = +t; rows.push(["+t", calls - a, state.n - b, kind(r)].join(" | ")); }
function t9() { const a = calls, b = state.n;  const r = ~o; rows.push(["~o", calls - a, state.n - b, kind(r)].join(" | ")); }
function t10() { const a = calls, b = state.n;  const r = o * 2; rows.push(["o * 2", calls - a, state.n - b, kind(r)].join(" | ")); }
function t11() { const a = calls, b = state.n;  const r = o / 1; rows.push(["o / 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t12() { const a = calls, b = state.n;  const r = o % 2; rows.push(["o % 2", calls - a, state.n - b, kind(r)].join(" | ")); }
function t13() { const a = calls, b = state.n;  const r = o ** 2; rows.push(["o ** 2", calls - a, state.n - b, kind(r)].join(" | ")); }
function t14() { const a = calls, b = state.n;  const r = o << 1; rows.push(["o << 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t15() { const a = calls, b = state.n;  const r = o >> 1; rows.push(["o >> 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t16() { const a = calls, b = state.n;  const r = o >>> 1; rows.push(["o >>> 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t17() { const a = calls, b = state.n;  const r = o & 1; rows.push(["o & 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t18() { const a = calls, b = state.n;  const r = o | 1; rows.push(["o | 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t19() { const a = calls, b = state.n;  const r = o ^ 1; rows.push(["o ^ 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t20() { const a = calls, b = state.n;  const r = o < 5; rows.push(["o < 5", calls - a, state.n - b, kind(r)].join(" | ")); }
function t21() { const a = calls, b = state.n;  const r = o > 5; rows.push(["o > 5", calls - a, state.n - b, kind(r)].join(" | ")); }
function t22() { const a = calls, b = state.n;  const r = o <= 3; rows.push(["o <= 3", calls - a, state.n - b, kind(r)].join(" | ")); }
function t23() { const a = calls, b = state.n;  const r = 5 >= o; rows.push(["5 >= o", calls - a, state.n - b, kind(r)].join(" | ")); }
function t24() { const a = calls, b = state.n;  const r = t < t; rows.push(["t < t", calls - a, state.n - b, kind(r)].join(" | ")); }
function t25() { const a = calls, b = state.n;  const r = o == 3; rows.push(["o == 3", calls - a, state.n - b, kind(r)].join(" | ")); }
function t26() { const a = calls, b = state.n;  const r = o != "3"; rows.push(["o != \"3\"", calls - a, state.n - b, kind(r)].join(" | ")); }
function t27() { const a = calls, b = state.n;  const r = "3" == t; rows.push(["\"3\" == t", calls - a, state.n - b, kind(r)].join(" | ")); }
function t28() { const a = calls, b = state.n;  const r = o == o; rows.push(["o == o", calls - a, state.n - b, kind(r)].join(" | ")); }
function t29() { const a = calls, b = state.n;  const r = o === 3; rows.push(["o === 3", calls - a, state.n - b, kind(r)].join(" | ")); }
function t30() { const a = calls, b = state.n;  const r = !o; rows.push(["!o", calls - a, state.n - b, kind(r)].join(" | ")); }
function t31() { const a = calls, b = state.n;  const r = maybe(rows.length) + 1; rows.push(["maybe(rows.length) + 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t32() { const a = calls, b = state.n;  const r = maybe(rows.length) == 3; rows.push(["maybe(rows.length) == 3", calls - a, state.n - b, kind(r)].join(" | ")); }
function t33() { const a = calls, b = state.n;  const r = `${maybe(rows.length)}`; rows.push(["`${maybe(rows.length)}`", calls - a, state.n - b, kind(r)].join(" | ")); }
function t34() { const a = calls, b = state.n;  const r = maybe(rows.length) < 4; rows.push(["maybe(rows.length) < 4", calls - a, state.n - b, kind(r)].join(" | ")); }
function t35() { const a = calls, b = state.n;  const r = String(o); rows.push(["String(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t36() { const a = calls, b = state.n;  const r = Number(o); rows.push(["Number(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t37() { const a = calls, b = state.n;  const r = Boolean(o); rows.push(["Boolean(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t38() { const a = calls, b = state.n;  const r = parseInt(t); rows.push(["parseInt(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t39() { const a = calls, b = state.n;  const r = parseFloat(t); rows.push(["parseFloat(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t40() { const a = calls, b = state.n;  const r = isNaN(o); rows.push(["isNaN(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t41() { const a = calls, b = state.n;  const r = isFinite(t); rows.push(["isFinite(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t42() { const a = calls, b = state.n;  const r = Math.max(o, 1); rows.push(["Math.max(o, 1)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t43() { const a = calls, b = state.n;  const r = Math.min(1, o, t); rows.push(["Math.min(1, o, t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t44() { const a = calls, b = state.n;  const r = Math.floor(o); rows.push(["Math.floor(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t45() { const a = calls, b = state.n;  const r = Math.pow(o, 2); rows.push(["Math.pow(o, 2)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t46() { const a = calls, b = state.n;  const r = Math.hypot(o, 4); rows.push(["Math.hypot(o, 4)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t47() { const a = calls, b = state.n;  const r = Math.abs(t); rows.push(["Math.abs(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t48() { const a = calls, b = state.n;  const r = arr[o]; rows.push(["arr[o]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t49() { const a = calls, b = state.n;  const r = rec[o]; rows.push(["rec[o]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t50() { const a = calls, b = state.n;  const r = rec[t]; rows.push(["rec[t]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t51() { const a = calls, b = state.n; rec[t] = "new"; const r = rec[3]; rows.push(["rec[t] = \"new\"; rec[3]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t52() { const a = calls, b = state.n; const w = { 3: 1 }; delete w[t]; const r = w; rows.push(["const w = { 3: 1 }; delete w[t]; w", calls - a, state.n - b, kind(r)].join(" | ")); }
function t53() { const a = calls, b = state.n; rec[o] += 1; const r = 0; rows.push(["rec[o] += 1; 0", calls - a, state.n - b, kind(r)].join(" | ")); }
function t54() { const a = calls, b = state.n;  const r = t in rec; rows.push(["t in rec", calls - a, state.n - b, kind(r)].join(" | ")); }
function t55() { const a = calls, b = state.n;  const r = rec.hasOwnProperty(o); rows.push(["rec.hasOwnProperty(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t56() { const a = calls, b = state.n;  const r = Object.hasOwn(rec, t); rows.push(["Object.hasOwn(rec, t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t57() { const a = calls, b = state.n;  const r = ({ [t]: 1 }); rows.push(["({ [t]: 1 })", calls - a, state.n - b, kind(r)].join(" | ")); }
function t58() { const a = calls, b = state.n;  const r = [o].join(); rows.push(["[o].join()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t59() { const a = calls, b = state.n;  const r = [o, t].toString(); rows.push(["[o, t].toString()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t60() { const a = calls, b = state.n;  const r = `${[t, [t]]}`; rows.push(["`${[t, [t]]}`", calls - a, state.n - b, kind(r)].join(" | ")); }
function t61() { const a = calls, b = state.n;  const r = [1].concat(o).join(); rows.push(["[1].concat(o).join()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t62() { const a = calls, b = state.n;  const r = [1, 2].join(t); rows.push(["[1, 2].join(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t63() { const a = calls, b = state.n;  const r = "abcdef".charAt(o); rows.push(["\"abcdef\".charAt(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t64() { const a = calls, b = state.n;  const r = "abcdef".at(o); rows.push(["\"abcdef\".at(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t65() { const a = calls, b = state.n;  const r = "abcdef".slice(o); rows.push(["\"abcdef\".slice(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t66() { const a = calls, b = state.n;  const r = "abcdef".substring(1, o); rows.push(["\"abcdef\".substring(1, o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t67() { const a = calls, b = state.n;  const r = "a3b".indexOf(t); rows.push(["\"a3b\".indexOf(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t68() { const a = calls, b = state.n;  const r = "a3b".includes(t); rows.push(["\"a3b\".includes(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t69() { const a = calls, b = state.n;  const r = "3b".startsWith(t); rows.push(["\"3b\".startsWith(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t70() { const a = calls, b = state.n;  const r = "a3b".split(t); rows.push(["\"a3b\".split(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t71() { const a = calls, b = state.n;  const r = "ab".repeat(o); rows.push(["\"ab\".repeat(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t72() { const a = calls, b = state.n;  const r = "abc".padStart(5, t); rows.push(["\"abc\".padStart(5, t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t73() { const a = calls, b = state.n;  const r = "abc".padEnd(o); rows.push(["\"abc\".padEnd(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t74() { const a = calls, b = state.n;  const r = "abc".concat(o, t); rows.push(["\"abc\".concat(o, t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t75() { const a = calls, b = state.n;  const r = "a3b".replace(t, "x"); rows.push(["\"a3b\".replace(t, \"x\")", calls - a, state.n - b, kind(r)].join(" | ")); }
function t76() { const a = calls, b = state.n;  const r = "a3b".replace("3", t); rows.push(["\"a3b\".replace(\"3\", t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t77() { const a = calls, b = state.n;  const r = "a3".replace(/3/, () => t); rows.push(["\"a3\".replace(/3/, () => t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t78() { const a = calls, b = state.n;  const r = "a3b3".replaceAll("3", t); rows.push(["\"a3b3\".replaceAll(\"3\", t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t79() { const a = calls, b = state.n;  const r = "abcdef".charCodeAt(o); rows.push(["\"abcdef\".charCodeAt(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t80() { const a = calls, b = state.n;  const r = "abcdef"[o]; rows.push(["\"abcdef\"[o]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t81() { const a = calls, b = state.n;  const r = "a3".lastIndexOf(t); rows.push(["\"a3\".lastIndexOf(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t82() { const a = calls, b = state.n;  const r = "abc".localeCompare(t); rows.push(["\"abc\".localeCompare(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t83() { const a = calls, b = state.n;  const r = String.fromCharCode(o); rows.push(["String.fromCharCode(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t84() { const a = calls, b = state.n;  const r = "a3".search(/3/); rows.push(["\"a3\".search(/3/)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t85() { const a = calls, b = state.n;  const r = arr.slice(o); rows.push(["arr.slice(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t86() { const a = calls, b = state.n;  const r = arr.at(o); rows.push(["arr.at(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t87() { const a = calls, b = state.n;  const r = arr.with(o, 9); rows.push(["arr.with(o, 9)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t88() { const a = calls, b = state.n;  const r = [1, 2, 3, 4, 5].splice(o); rows.push(["[1, 2, 3, 4, 5].splice(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t89() { const a = calls, b = state.n;  const r = arr.includes(1, o); rows.push(["arr.includes(1, o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t90() { const a = calls, b = state.n;  const r = arr.indexOf(4, o); rows.push(["arr.indexOf(4, o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t91() { const a = calls, b = state.n;  const r = [1, [2, [3]]].flat(o); rows.push(["[1, [2, [3]]].flat(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t92() { const a = calls, b = state.n;  const r = [1, 2, 3, 4].fill(0, o); rows.push(["[1, 2, 3, 4].fill(0, o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t93() { const a = calls, b = state.n;  const r = [3, 1, 2].sort((a, b) => o); rows.push(["[3, 1, 2].sort((a, b) => o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t94() { const a = calls, b = state.n; ta[0] = o; const r = ta[0]; rows.push(["ta[0] = o; ta[0]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t95() { const a = calls, b = state.n;  const r = new Uint8Array([o, 1]); rows.push(["new Uint8Array([o, 1])", calls - a, state.n - b, kind(r)].join(" | ")); }
function t96() { const a = calls, b = state.n;  const r = Uint8Array.from([o]); rows.push(["Uint8Array.from([o])", calls - a, state.n - b, kind(r)].join(" | ")); }
function t97() { const a = calls, b = state.n; ta.set([t, 1]); const r = ta[0]; rows.push(["ta.set([t, 1]); ta[0]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t98() { const a = calls, b = state.n;  const r = new Array(2).fill(o).join(); rows.push(["new Array(2).fill(o).join()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t99() { const a = calls, b = state.n;  const r = [t, 1].sort().length; rows.push(["[t, 1].sort().length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t100() { const a = calls, b = state.n; const w = [1, 2, 3, 4]; w.length = o; const r = w; rows.push(["const w = [1, 2, 3, 4]; w.length = o; w", calls - a, state.n - b, kind(r)].join(" | ")); }
function t101() { const a = calls, b = state.n;  const r = new Error(t).message; rows.push(["new Error(t).message", calls - a, state.n - b, kind(r)].join(" | ")); }
function t102() { const a = calls, b = state.n;  const r = Symbol(t).description; rows.push(["Symbol(t).description", calls - a, state.n - b, kind(r)].join(" | ")); }
function t103() { const a = calls, b = state.n;  const r = re.test(t); rows.push(["re.test(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t104() { const a = calls, b = state.n;  const r = /(3)/.exec(t)[1]; rows.push(["/(3)/.exec(t)[1]", calls - a, state.n - b, kind(r)].join(" | ")); }
function t105() { const a = calls, b = state.n;  const r = new RegExp(t).source; rows.push(["new RegExp(t).source", calls - a, state.n - b, kind(r)].join(" | ")); }
function t106() { const a = calls, b = state.n;  const r = JSON.parse(t); rows.push(["JSON.parse(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t107() { const a = calls, b = state.n;  const r = JSON.stringify({ a: 1 }, null, 1); rows.push(["JSON.stringify({ a: 1 }, null, 1)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t108() { const a = calls, b = state.n;  const r = (5.12345).toFixed(o); rows.push(["(5.12345).toFixed(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t109() { const a = calls, b = state.n;  const r = (255).toString(o); rows.push(["(255).toString(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t110() { const a = calls, b = state.n;  const r = (1.5).toPrecision(o); rows.push(["(1.5).toPrecision(o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t111() { const a = calls, b = state.n;  const r = Object.fromEntries([[t, 1]]); rows.push(["Object.fromEntries([[t, 1]])", calls - a, state.n - b, kind(r)].join(" | ")); }
function t112() { const a = calls, b = state.n;  const r = Object.groupBy([1, 2], () => t); rows.push(["Object.groupBy([1, 2], () => t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t113() { const a = calls, b = state.n;  const r = Object.defineProperty({}, t, { value: 1, enumerable: true }); rows.push(["Object.defineProperty({}, t, { value: 1, enumerable: true })", calls - a, state.n - b, kind(r)].join(" | ")); }
function t114() { const a = calls, b = state.n;  const r = encodeURIComponent(t); rows.push(["encodeURIComponent(t)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t115() { const a = calls, b = state.n;  const r = new Date(o).getTime(); rows.push(["new Date(o).getTime()", calls - a, state.n - b, kind(r)].join(" | ")); }
function t116() { const a = calls, b = state.n;  const r = Date.UTC(2000 - o); rows.push(["Date.UTC(2000 - o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t117() { const a = calls, b = state.n;  const r = Array.from({ length: o }).length; rows.push(["Array.from({ length: o }).length", calls - a, state.n - b, kind(r)].join(" | ")); }
function t118() { const a = calls, b = state.n; let z = o; z++; const r = z; rows.push(["let z = o; z++; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t119() { const a = calls, b = state.n; let z = o; z += 1; const r = z; rows.push(["let z = o; z += 1; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t120() { const a = calls, b = state.n; let z = t; z += 1; const r = z; rows.push(["let z = t; z += 1; z", calls - a, state.n - b, kind(r)].join(" | ")); }
function t121() { const a = calls, b = state.n;  const r = String(tagged); rows.push(["String(tagged)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t122() { const a = calls, b = state.n;  const r = Object.prototype.toString.call(tagged); rows.push(["Object.prototype.toString.call(tagged)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t123() { const a = calls, b = state.n;  const r = `${tagged}`; rows.push(["`${tagged}`", calls - a, state.n - b, kind(r)].join(" | ")); }
function t124() { const a = calls, b = state.n;  const r = [tagged] + 1; rows.push(["[tagged] + 1", calls - a, state.n - b, kind(r)].join(" | ")); }
function t125() { const a = calls, b = state.n;  const r = "a,b".split(",", o); rows.push(["\"a,b\".split(\",\", o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t126() { const a = calls, b = state.n;  const r = [1, 2, 3].reduce((x, y) => x + y, o); rows.push(["[1, 2, 3].reduce((x, y) => x + y, o)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t127() { const a = calls, b = state.n;  const r = [o, o].map(Number); rows.push(["[o, o].map(Number)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t128() { const a = calls, b = state.n;  const r = [o, t].map(String); rows.push(["[o, t].map(String)", calls - a, state.n - b, kind(r)].join(" | ")); }
function t129() { const a = calls, b = state.n;  const r = [2, 1].map((x) => x + o); rows.push(["[2, 1].map((x) => x + o)", calls - a, state.n - b, kind(r)].join(" | ")); }
for (const [f, name] of [[t0, "t0"], [t1, "t1"], [t2, "t2"], [t3, "t3"], [t4, "t4"], [t5, "t5"], [t6, "t6"], [t7, "t7"], [t8, "t8"], [t9, "t9"], [t10, "t10"], [t11, "t11"], [t12, "t12"], [t13, "t13"], [t14, "t14"], [t15, "t15"], [t16, "t16"], [t17, "t17"], [t18, "t18"], [t19, "t19"], [t20, "t20"], [t21, "t21"], [t22, "t22"], [t23, "t23"], [t24, "t24"], [t25, "t25"], [t26, "t26"], [t27, "t27"], [t28, "t28"], [t29, "t29"], [t30, "t30"], [t31, "t31"], [t32, "t32"], [t33, "t33"], [t34, "t34"], [t35, "t35"], [t36, "t36"], [t37, "t37"], [t38, "t38"], [t39, "t39"], [t40, "t40"], [t41, "t41"], [t42, "t42"], [t43, "t43"], [t44, "t44"], [t45, "t45"], [t46, "t46"], [t47, "t47"], [t48, "t48"], [t49, "t49"], [t50, "t50"], [t51, "t51"], [t52, "t52"], [t53, "t53"], [t54, "t54"], [t55, "t55"], [t56, "t56"], [t57, "t57"], [t58, "t58"], [t59, "t59"], [t60, "t60"], [t61, "t61"], [t62, "t62"], [t63, "t63"], [t64, "t64"], [t65, "t65"], [t66, "t66"], [t67, "t67"], [t68, "t68"], [t69, "t69"], [t70, "t70"], [t71, "t71"], [t72, "t72"], [t73, "t73"], [t74, "t74"], [t75, "t75"], [t76, "t76"], [t77, "t77"], [t78, "t78"], [t79, "t79"], [t80, "t80"], [t81, "t81"], [t82, "t82"], [t83, "t83"], [t84, "t84"], [t85, "t85"], [t86, "t86"], [t87, "t87"], [t88, "t88"], [t89, "t89"], [t90, "t90"], [t91, "t91"], [t92, "t92"], [t93, "t93"], [t94, "t94"], [t95, "t95"], [t96, "t96"], [t97, "t97"], [t98, "t98"], [t99, "t99"], [t100, "t100"], [t101, "t101"], [t102, "t102"], [t103, "t103"], [t104, "t104"], [t105, "t105"], [t106, "t106"], [t107, "t107"], [t108, "t108"], [t109, "t109"], [t110, "t110"], [t111, "t111"], [t112, "t112"], [t113, "t113"], [t114, "t114"], [t115, "t115"], [t116, "t116"], [t117, "t117"], [t118, "t118"], [t119, "t119"], [t120, "t120"], [t121, "t121"], [t122, "t122"], [t123, "t123"], [t124, "t124"], [t125, "t125"], [t126, "t126"], [t127, "t127"], [t128, "t128"], [t129, "t129"]]) { tell(f, name); tell(f, name); }
try { const a = calls, b = state.n;  const r = `${o}`; log.push([0, calls - a, state.n - b].join()); } catch (e) { log.push(0 + " " + e.name); }
try { const a = calls, b = state.n;  const r = `a${t}b${o}`; log.push([1, calls - a, state.n - b].join()); } catch (e) { log.push(1 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o + ""; log.push([2, calls - a, state.n - b].join()); } catch (e) { log.push(2 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "" + t; log.push([3, calls - a, state.n - b].join()); } catch (e) { log.push(3 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o + 1; log.push([4, calls - a, state.n - b].join()); } catch (e) { log.push(4 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o - 1; log.push([5, calls - a, state.n - b].join()); } catch (e) { log.push(5 + " " + e.name); }
try { const a = calls, b = state.n;  const r = -o; log.push([6, calls - a, state.n - b].join()); } catch (e) { log.push(6 + " " + e.name); }
try { const a = calls, b = state.n;  const r = +o; log.push([7, calls - a, state.n - b].join()); } catch (e) { log.push(7 + " " + e.name); }
try { const a = calls, b = state.n;  const r = +t; log.push([8, calls - a, state.n - b].join()); } catch (e) { log.push(8 + " " + e.name); }
try { const a = calls, b = state.n;  const r = ~o; log.push([9, calls - a, state.n - b].join()); } catch (e) { log.push(9 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o * 2; log.push([10, calls - a, state.n - b].join()); } catch (e) { log.push(10 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o / 1; log.push([11, calls - a, state.n - b].join()); } catch (e) { log.push(11 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o % 2; log.push([12, calls - a, state.n - b].join()); } catch (e) { log.push(12 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o ** 2; log.push([13, calls - a, state.n - b].join()); } catch (e) { log.push(13 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o << 1; log.push([14, calls - a, state.n - b].join()); } catch (e) { log.push(14 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o >> 1; log.push([15, calls - a, state.n - b].join()); } catch (e) { log.push(15 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o >>> 1; log.push([16, calls - a, state.n - b].join()); } catch (e) { log.push(16 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o & 1; log.push([17, calls - a, state.n - b].join()); } catch (e) { log.push(17 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o | 1; log.push([18, calls - a, state.n - b].join()); } catch (e) { log.push(18 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o ^ 1; log.push([19, calls - a, state.n - b].join()); } catch (e) { log.push(19 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o < 5; log.push([20, calls - a, state.n - b].join()); } catch (e) { log.push(20 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o > 5; log.push([21, calls - a, state.n - b].join()); } catch (e) { log.push(21 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o <= 3; log.push([22, calls - a, state.n - b].join()); } catch (e) { log.push(22 + " " + e.name); }
try { const a = calls, b = state.n;  const r = 5 >= o; log.push([23, calls - a, state.n - b].join()); } catch (e) { log.push(23 + " " + e.name); }
try { const a = calls, b = state.n;  const r = t < t; log.push([24, calls - a, state.n - b].join()); } catch (e) { log.push(24 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o == 3; log.push([25, calls - a, state.n - b].join()); } catch (e) { log.push(25 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o != "3"; log.push([26, calls - a, state.n - b].join()); } catch (e) { log.push(26 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "3" == t; log.push([27, calls - a, state.n - b].join()); } catch (e) { log.push(27 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o == o; log.push([28, calls - a, state.n - b].join()); } catch (e) { log.push(28 + " " + e.name); }
try { const a = calls, b = state.n;  const r = o === 3; log.push([29, calls - a, state.n - b].join()); } catch (e) { log.push(29 + " " + e.name); }
try { const a = calls, b = state.n;  const r = !o; log.push([30, calls - a, state.n - b].join()); } catch (e) { log.push(30 + " " + e.name); }
try { const a = calls, b = state.n;  const r = maybe(rows.length) + 1; log.push([31, calls - a, state.n - b].join()); } catch (e) { log.push(31 + " " + e.name); }
try { const a = calls, b = state.n;  const r = maybe(rows.length) == 3; log.push([32, calls - a, state.n - b].join()); } catch (e) { log.push(32 + " " + e.name); }
try { const a = calls, b = state.n;  const r = `${maybe(rows.length)}`; log.push([33, calls - a, state.n - b].join()); } catch (e) { log.push(33 + " " + e.name); }
try { const a = calls, b = state.n;  const r = maybe(rows.length) < 4; log.push([34, calls - a, state.n - b].join()); } catch (e) { log.push(34 + " " + e.name); }
try { const a = calls, b = state.n;  const r = String(o); log.push([35, calls - a, state.n - b].join()); } catch (e) { log.push(35 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Number(o); log.push([36, calls - a, state.n - b].join()); } catch (e) { log.push(36 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Boolean(o); log.push([37, calls - a, state.n - b].join()); } catch (e) { log.push(37 + " " + e.name); }
try { const a = calls, b = state.n;  const r = parseInt(t); log.push([38, calls - a, state.n - b].join()); } catch (e) { log.push(38 + " " + e.name); }
try { const a = calls, b = state.n;  const r = parseFloat(t); log.push([39, calls - a, state.n - b].join()); } catch (e) { log.push(39 + " " + e.name); }
try { const a = calls, b = state.n;  const r = isNaN(o); log.push([40, calls - a, state.n - b].join()); } catch (e) { log.push(40 + " " + e.name); }
try { const a = calls, b = state.n;  const r = isFinite(t); log.push([41, calls - a, state.n - b].join()); } catch (e) { log.push(41 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Math.max(o, 1); log.push([42, calls - a, state.n - b].join()); } catch (e) { log.push(42 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Math.min(1, o, t); log.push([43, calls - a, state.n - b].join()); } catch (e) { log.push(43 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Math.floor(o); log.push([44, calls - a, state.n - b].join()); } catch (e) { log.push(44 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Math.pow(o, 2); log.push([45, calls - a, state.n - b].join()); } catch (e) { log.push(45 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Math.hypot(o, 4); log.push([46, calls - a, state.n - b].join()); } catch (e) { log.push(46 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Math.abs(t); log.push([47, calls - a, state.n - b].join()); } catch (e) { log.push(47 + " " + e.name); }
try { const a = calls, b = state.n;  const r = arr[o]; log.push([48, calls - a, state.n - b].join()); } catch (e) { log.push(48 + " " + e.name); }
try { const a = calls, b = state.n;  const r = rec[o]; log.push([49, calls - a, state.n - b].join()); } catch (e) { log.push(49 + " " + e.name); }
try { const a = calls, b = state.n;  const r = rec[t]; log.push([50, calls - a, state.n - b].join()); } catch (e) { log.push(50 + " " + e.name); }
try { const a = calls, b = state.n; rec[t] = "new"; const r = rec[3]; log.push([51, calls - a, state.n - b].join()); } catch (e) { log.push(51 + " " + e.name); }
try { const a = calls, b = state.n; const w = { 3: 1 }; delete w[t]; const r = w; log.push([52, calls - a, state.n - b].join()); } catch (e) { log.push(52 + " " + e.name); }
try { const a = calls, b = state.n; rec[o] += 1; const r = 0; log.push([53, calls - a, state.n - b].join()); } catch (e) { log.push(53 + " " + e.name); }
try { const a = calls, b = state.n;  const r = t in rec; log.push([54, calls - a, state.n - b].join()); } catch (e) { log.push(54 + " " + e.name); }
try { const a = calls, b = state.n;  const r = rec.hasOwnProperty(o); log.push([55, calls - a, state.n - b].join()); } catch (e) { log.push(55 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.hasOwn(rec, t); log.push([56, calls - a, state.n - b].join()); } catch (e) { log.push(56 + " " + e.name); }
try { const a = calls, b = state.n;  const r = ({ [t]: 1 }); log.push([57, calls - a, state.n - b].join()); } catch (e) { log.push(57 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [o].join(); log.push([58, calls - a, state.n - b].join()); } catch (e) { log.push(58 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [o, t].toString(); log.push([59, calls - a, state.n - b].join()); } catch (e) { log.push(59 + " " + e.name); }
try { const a = calls, b = state.n;  const r = `${[t, [t]]}`; log.push([60, calls - a, state.n - b].join()); } catch (e) { log.push(60 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [1].concat(o).join(); log.push([61, calls - a, state.n - b].join()); } catch (e) { log.push(61 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [1, 2].join(t); log.push([62, calls - a, state.n - b].join()); } catch (e) { log.push(62 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abcdef".charAt(o); log.push([63, calls - a, state.n - b].join()); } catch (e) { log.push(63 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abcdef".at(o); log.push([64, calls - a, state.n - b].join()); } catch (e) { log.push(64 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abcdef".slice(o); log.push([65, calls - a, state.n - b].join()); } catch (e) { log.push(65 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abcdef".substring(1, o); log.push([66, calls - a, state.n - b].join()); } catch (e) { log.push(66 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a3b".indexOf(t); log.push([67, calls - a, state.n - b].join()); } catch (e) { log.push(67 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a3b".includes(t); log.push([68, calls - a, state.n - b].join()); } catch (e) { log.push(68 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "3b".startsWith(t); log.push([69, calls - a, state.n - b].join()); } catch (e) { log.push(69 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a3b".split(t); log.push([70, calls - a, state.n - b].join()); } catch (e) { log.push(70 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "ab".repeat(o); log.push([71, calls - a, state.n - b].join()); } catch (e) { log.push(71 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abc".padStart(5, t); log.push([72, calls - a, state.n - b].join()); } catch (e) { log.push(72 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abc".padEnd(o); log.push([73, calls - a, state.n - b].join()); } catch (e) { log.push(73 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abc".concat(o, t); log.push([74, calls - a, state.n - b].join()); } catch (e) { log.push(74 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a3b".replace(t, "x"); log.push([75, calls - a, state.n - b].join()); } catch (e) { log.push(75 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a3b".replace("3", t); log.push([76, calls - a, state.n - b].join()); } catch (e) { log.push(76 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a3".replace(/3/, () => t); log.push([77, calls - a, state.n - b].join()); } catch (e) { log.push(77 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a3b3".replaceAll("3", t); log.push([78, calls - a, state.n - b].join()); } catch (e) { log.push(78 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abcdef".charCodeAt(o); log.push([79, calls - a, state.n - b].join()); } catch (e) { log.push(79 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abcdef"[o]; log.push([80, calls - a, state.n - b].join()); } catch (e) { log.push(80 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a3".lastIndexOf(t); log.push([81, calls - a, state.n - b].join()); } catch (e) { log.push(81 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "abc".localeCompare(t); log.push([82, calls - a, state.n - b].join()); } catch (e) { log.push(82 + " " + e.name); }
try { const a = calls, b = state.n;  const r = String.fromCharCode(o); log.push([83, calls - a, state.n - b].join()); } catch (e) { log.push(83 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a3".search(/3/); log.push([84, calls - a, state.n - b].join()); } catch (e) { log.push(84 + " " + e.name); }
try { const a = calls, b = state.n;  const r = arr.slice(o); log.push([85, calls - a, state.n - b].join()); } catch (e) { log.push(85 + " " + e.name); }
try { const a = calls, b = state.n;  const r = arr.at(o); log.push([86, calls - a, state.n - b].join()); } catch (e) { log.push(86 + " " + e.name); }
try { const a = calls, b = state.n;  const r = arr.with(o, 9); log.push([87, calls - a, state.n - b].join()); } catch (e) { log.push(87 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [1, 2, 3, 4, 5].splice(o); log.push([88, calls - a, state.n - b].join()); } catch (e) { log.push(88 + " " + e.name); }
try { const a = calls, b = state.n;  const r = arr.includes(1, o); log.push([89, calls - a, state.n - b].join()); } catch (e) { log.push(89 + " " + e.name); }
try { const a = calls, b = state.n;  const r = arr.indexOf(4, o); log.push([90, calls - a, state.n - b].join()); } catch (e) { log.push(90 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [1, [2, [3]]].flat(o); log.push([91, calls - a, state.n - b].join()); } catch (e) { log.push(91 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [1, 2, 3, 4].fill(0, o); log.push([92, calls - a, state.n - b].join()); } catch (e) { log.push(92 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [3, 1, 2].sort((a, b) => o); log.push([93, calls - a, state.n - b].join()); } catch (e) { log.push(93 + " " + e.name); }
try { const a = calls, b = state.n; ta[0] = o; const r = ta[0]; log.push([94, calls - a, state.n - b].join()); } catch (e) { log.push(94 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new Uint8Array([o, 1]); log.push([95, calls - a, state.n - b].join()); } catch (e) { log.push(95 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Uint8Array.from([o]); log.push([96, calls - a, state.n - b].join()); } catch (e) { log.push(96 + " " + e.name); }
try { const a = calls, b = state.n; ta.set([t, 1]); const r = ta[0]; log.push([97, calls - a, state.n - b].join()); } catch (e) { log.push(97 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new Array(2).fill(o).join(); log.push([98, calls - a, state.n - b].join()); } catch (e) { log.push(98 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [t, 1].sort().length; log.push([99, calls - a, state.n - b].join()); } catch (e) { log.push(99 + " " + e.name); }
try { const a = calls, b = state.n; const w = [1, 2, 3, 4]; w.length = o; const r = w; log.push([100, calls - a, state.n - b].join()); } catch (e) { log.push(100 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new Error(t).message; log.push([101, calls - a, state.n - b].join()); } catch (e) { log.push(101 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Symbol(t).description; log.push([102, calls - a, state.n - b].join()); } catch (e) { log.push(102 + " " + e.name); }
try { const a = calls, b = state.n;  const r = re.test(t); log.push([103, calls - a, state.n - b].join()); } catch (e) { log.push(103 + " " + e.name); }
try { const a = calls, b = state.n;  const r = /(3)/.exec(t)[1]; log.push([104, calls - a, state.n - b].join()); } catch (e) { log.push(104 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new RegExp(t).source; log.push([105, calls - a, state.n - b].join()); } catch (e) { log.push(105 + " " + e.name); }
try { const a = calls, b = state.n;  const r = JSON.parse(t); log.push([106, calls - a, state.n - b].join()); } catch (e) { log.push(106 + " " + e.name); }
try { const a = calls, b = state.n;  const r = JSON.stringify({ a: 1 }, null, 1); log.push([107, calls - a, state.n - b].join()); } catch (e) { log.push(107 + " " + e.name); }
try { const a = calls, b = state.n;  const r = (5.12345).toFixed(o); log.push([108, calls - a, state.n - b].join()); } catch (e) { log.push(108 + " " + e.name); }
try { const a = calls, b = state.n;  const r = (255).toString(o); log.push([109, calls - a, state.n - b].join()); } catch (e) { log.push(109 + " " + e.name); }
try { const a = calls, b = state.n;  const r = (1.5).toPrecision(o); log.push([110, calls - a, state.n - b].join()); } catch (e) { log.push(110 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.fromEntries([[t, 1]]); log.push([111, calls - a, state.n - b].join()); } catch (e) { log.push(111 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.groupBy([1, 2], () => t); log.push([112, calls - a, state.n - b].join()); } catch (e) { log.push(112 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.defineProperty({}, t, { value: 1, enumerable: true }); log.push([113, calls - a, state.n - b].join()); } catch (e) { log.push(113 + " " + e.name); }
try { const a = calls, b = state.n;  const r = encodeURIComponent(t); log.push([114, calls - a, state.n - b].join()); } catch (e) { log.push(114 + " " + e.name); }
try { const a = calls, b = state.n;  const r = new Date(o).getTime(); log.push([115, calls - a, state.n - b].join()); } catch (e) { log.push(115 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Date.UTC(2000 - o); log.push([116, calls - a, state.n - b].join()); } catch (e) { log.push(116 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Array.from({ length: o }).length; log.push([117, calls - a, state.n - b].join()); } catch (e) { log.push(117 + " " + e.name); }
try { const a = calls, b = state.n; let z = o; z++; const r = z; log.push([118, calls - a, state.n - b].join()); } catch (e) { log.push(118 + " " + e.name); }
try { const a = calls, b = state.n; let z = o; z += 1; const r = z; log.push([119, calls - a, state.n - b].join()); } catch (e) { log.push(119 + " " + e.name); }
try { const a = calls, b = state.n; let z = t; z += 1; const r = z; log.push([120, calls - a, state.n - b].join()); } catch (e) { log.push(120 + " " + e.name); }
try { const a = calls, b = state.n;  const r = String(tagged); log.push([121, calls - a, state.n - b].join()); } catch (e) { log.push(121 + " " + e.name); }
try { const a = calls, b = state.n;  const r = Object.prototype.toString.call(tagged); log.push([122, calls - a, state.n - b].join()); } catch (e) { log.push(122 + " " + e.name); }
try { const a = calls, b = state.n;  const r = `${tagged}`; log.push([123, calls - a, state.n - b].join()); } catch (e) { log.push(123 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [tagged] + 1; log.push([124, calls - a, state.n - b].join()); } catch (e) { log.push(124 + " " + e.name); }
try { const a = calls, b = state.n;  const r = "a,b".split(",", o); log.push([125, calls - a, state.n - b].join()); } catch (e) { log.push(125 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [1, 2, 3].reduce((x, y) => x + y, o); log.push([126, calls - a, state.n - b].join()); } catch (e) { log.push(126 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [o, o].map(Number); log.push([127, calls - a, state.n - b].join()); } catch (e) { log.push(127 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [o, t].map(String); log.push([128, calls - a, state.n - b].join()); } catch (e) { log.push(128 + " " + e.name); }
try { const a = calls, b = state.n;  const r = [2, 1].map((x) => x + o); log.push([129, calls - a, state.n - b].join()); } catch (e) { log.push(129 + " " + e.name); }
console.log(rows.join("\n"));
console.log(log.join("; "));
console.log(calls, state.n);
