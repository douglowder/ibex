// Tests whose results are kept in variables, and used after the variables they're about may have changed.
const show = (x) => (x === undefined ? "undefined" : typeof x === "function" ? "function" : JSON.stringify(x));
const inputs = [[1, 2], "text", 5, 0, "", null, undefined, { list: [3, 4], name: "n" }, { list: null, name: "" }, true, [], { list: "no", name: 7 }];
const tests = {
  plain(x) { const list = Array.isArray(x); if (list) return x.length; return typeof x; },
  not(x) { const other = !Array.isArray(x); if (!other) return x.concat(9); return "other"; },
  twice(x) { const list = !!Array.isArray(x); return list ? x.map((y) => y + 1) : 0; },
  both(x) { const text = typeof x === "string" && x.length > 0; if (text) return x.toUpperCase(); return show(x); },
  object(x) { const is = x && typeof x === "object"; if (is) return Object.keys(x).length; return is === x ? "same" : "false"; },
  objects(x) { const is = typeof x === "object" && x !== null; return is ? "list" in x : x; },
  either(x) { const none = x === null || x === undefined; return none ? "none" : x.toString(); },
  missing(x) { const none = x == null; if (none) return x === null ? "null" : "undefined"; return String(x.name); },
  number(x) { const n = typeof x === "number"; const y = n ? x * 2 : -1; return n ? x + y : y; },
  // The variable has another value by now.
  changed(x) { const list = Array.isArray(x); x = [x]; if (list) return x[0].length; return x.length; },
  replaced(x) { let list = Array.isArray(x); if (!list) { x = [x]; list = Array.isArray(x); } return list ? x.length : "never"; },
  replacedByText(x) { let list = Array.isArray(x); if (list) { x = "was a list"; } if (list) return x.toUpperCase(); return typeof x; },
  onlySome(x, i) { let list = Array.isArray(x); if (i % 2) { x = i; } return list ? (typeof x === "number" ? x : x.length) : "no"; },
  onlySomeTests(x, i) { let list = false; if (i % 3) list = Array.isArray(x); return list ? x.length : show(x); },
  late(x, i) { let ok = i % 2 === 0; if (ok) ok = Array.isArray(x); else ok = typeof x === "string"; return ok ? x.length : -1; },
  wrong(x, i) { let ok = Array.isArray(x); if (i % 2) ok = true; return ok ? (x ? show(x.length) : show(x)) : "not"; },
  loop(x) { let out = "", y = x, list = Array.isArray(y); for (let i = 0; i < 3; i++) { out += list ? y.length : typeof y; y = list ? y[0] : [y]; list = Array.isArray(y); } return out; },
  loopStale(x) { let out = "", y = x, list = Array.isArray(y); for (let i = 0; i < 3; i++) { out += list ? (Array.isArray(y) ? y.length : "stale") : typeof y; y = i ? y : 5; } return out; },
  property(x) { if (x === null || typeof x !== "object") return 0; const list = Array.isArray(x.list); return list ? x.list.length : show(x.list); },
  propertyChanged(x) { if (x === null || typeof x !== "object") return 0; const o = { list: x.list }; const list = Array.isArray(o.list); o.list = 7; return list ? o.list + 1 : show(o.list); },
  propertyOf(x) { if (x === null || typeof x !== "object") return 0; const named = typeof x.name === "string"; const other = { name: 5 }; if (named) return x.name.length + other.name; return show(x.name); },
  compared(x, i) { const small = i < 5; let n = small ? i : 100; const same = n === i; return same ? n : -n; },
  between(x, i) { const list = [10, 20, 30, 40], inside = i >= 0 && i < list.length; return inside ? list[i] : "outside"; },
  betweenChanged(x, i) { const list = [10, 20, 30, 40], inside = i < list.length; if (i % 2) list.length = 1; return inside ? show(list[i]) : "outside"; },
  nullish(x) { const has = x?.list != null; return has ? show(x.list[0]) : "no list"; },
  shared(x) { const list = Array.isArray(x); const f = () => (list ? x.length : -1); return f() + f(); },
  sharedChanged(x) { const list = Array.isArray(x); const f = () => { x = "z"; }; f(); return list ? x.length : x; },
  thrown(x) { let list = false; try { list = Array.isArray(x); if (!list) throw x; return x.length; } catch (e) { return list ? "never" : typeof e; } },
  choice(x, i) { const which = i % 2 ? Array.isArray(x) : typeof x === "string"; return which ? x.length : "neither"; },
  switched(x, i) { let ok; switch (i % 3) { case 0: ok = Array.isArray(x); break; case 1: ok = typeof x === "string"; break; default: ok = false; } return ok ? x.length : "none"; },
  many(x, i) { let ok = Array.isArray(x); for (let j = 0; j < i % 4; j++) ok = !ok; return ok; },
};
for (const name in tests) console.log(name, inputs.map((x, i) => show(tests[name](x, i))).join(" "));
// The same with values that are always of one kind, so that some ways are never taken.
const words = ["a", "bc", ""], sizes = words.map((w) => { const full = w !== ""; return full ? w.charCodeAt(0) : w.length; });
console.log(sizes.join(), words.map((w) => { const e = !w || w.length > 1; return e ? w + "!" : w; }).join());
function chunk(list, size) { const out = []; let part = null; for (const x of list) { const full = part !== null && part.length === size; if (part === null || full) { part = []; out.push(part); } part.push(x); } return out; }
console.log(JSON.stringify(chunk([1, 2, 3, 4, 5], 2)));
const or = (a, b) => { const v = a || b; return v; }, and = (a, b) => { const v = a && b; return v; };
console.log([[0, "x"], ["", 0], [null, undefined], [1, 2], [NaN, "n"]].map(([a, b]) => show(or(a, b)) + show(and(a, b))).join(" "));
