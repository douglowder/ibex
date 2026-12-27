// Functions of the program that built-in functions call, and that change variables read before and after the call.
let calls = 0;
const state = { n: 0 }, rows = [], log = [], source = JSON.parse('["b", "(.)\\\\1", "a", "[a-z]", ","]');
const hit = (x) => { calls++; state.n++; return x; };
const tell = (r) => typeof r === "object" && r !== null ? JSON.stringify(r) : String(r);
const text = "abba,cd", list = [3, 1, 2], typed = Float64Array.of(3, 1, 2), set = new Set(list), map = new Map([["a", 1], ["b", 2]]);
const [plain, back, one, some, comma] = source.map((s, i) => new RegExp(s, i % 2 ? "g" : ""));
const plainText = source[0];
function* items() { hit(0); yield 1; hit(0); yield 2; }
const tests = [
  () => { const a = calls, b = state.n, r = text.replace(plain, () => hit("-")); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = text.replace(back, (m, x) => hit(x)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = text.replace(some, (m) => hit(m + ".")); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = text.replace(plainText, () => hit("-")); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = text.replaceAll(plainText, () => hit("-")); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = text.replaceAll(back, (m) => hit(m.length)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = text.replace(/b+/g, (m) => hit(m.length)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = text.replace(/(.)\1/, (m) => hit(m.length)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = "".replace.call(text, one, () => hit("+")); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = text.replace(comma, () => hit(";")).split(";"); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.map((x) => hit(x * 2)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.filter((x) => hit(x) > 1); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.reduce((x, y) => hit(x + y), 0); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.reduceRight((x, y) => hit(x + y)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n; list.forEach((x) => { hit(x); }); return [a - calls, b - state.n]; },
  () => { const a = calls, b = state.n, r = list.some((x) => hit(x) === 1); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.every((x) => hit(x) !== 1); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.find((x) => hit(x) === 1); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.findIndex((x) => hit(x) === 1); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.findLast((x) => hit(x) === 1); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.findLastIndex((x) => hit(x) === 1); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.flatMap((x) => hit([x, x])); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = list.toSorted((x, y) => { calls = a + 1; state.n = b + 1; return x - y; }); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = [...list].sort((x, y) => { calls = a + 1; state.n = b + 1; return y - x; }); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = Array.from(list, (x) => hit(x + 1)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = Array.from({ length: 2 }, (_, i) => hit(i)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = Array.from(items(), (x) => hit(x)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = typed.map((x) => hit(x * 2)); return [a - calls, b - state.n, r[0]]; },
  () => { const a = calls, b = state.n, r = typed.filter((x) => hit(x) > 1); return [a - calls, b - state.n, r.length]; },
  () => { const a = calls, b = state.n, r = typed.reduce((x, y) => hit(x + y)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = Float64Array.from(typed).sort((x, y) => { calls = a + 1; state.n = b + 1; return y - x; }); return [a - calls, b - state.n, r[0]]; },
  () => { const a = calls, b = state.n, r = Uint8Array.from(list, (x) => hit(x)); return [a - calls, b - state.n, r[0]]; },
  () => { const a = calls, b = state.n; typed.forEach((x) => { hit(x); }); return [a - calls, b - state.n]; },
  () => { const a = calls, b = state.n; map.forEach((x) => { hit(x); }); return [a - calls, b - state.n]; },
  () => { const a = calls, b = state.n; set.forEach((x) => { hit(x); }); return [a - calls, b - state.n]; },
  () => { const a = calls, b = state.n, r = Object.groupBy(list, (x) => hit(x > 1 ? "big" : "small")); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = Map.groupBy(list, (x) => hit(x > 1)); return [a - calls, b - state.n, r.size]; },
  () => { const a = calls, b = state.n, r = JSON.stringify({ x: { toJSON() { return hit("j"); } } }); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = JSON.stringify([{ toJSON: (k) => hit(k) }, 1], null, 2); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = hit.call(null, 5); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = hit.apply(null, [6]); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = hit.bind(null, 7)(); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n, r = Math.max(...list.map(hit)); return [a - calls, b - state.n, r]; },
  () => { const a = calls, b = state.n; const p = new Promise((done) => { hit(0); done(1); }); return [a - calls, b - state.n, p instanceof Promise]; },
  () => { const a = calls, b = state.n; const p = Promise.resolve(1).then(hit); return [a - calls, b - state.n, p instanceof Promise]; },
];
for (const t of tests) for (let i = 0; i < 2; i++) rows.push(tell(t()));
{ const a = calls, b = state.n, r = text.replace(back, (m) => hit(m.length)); log.push(calls - a, state.n - b, r); }
{ const a = calls, b = state.n, r = text.replaceAll(plainText, () => hit("/")); log.push(calls - a, state.n - b, r); }
{ const a = calls, b = state.n, r = list.map((x) => hit(x)); log.push(calls - a, state.n - b, r.length); }
{ const a = calls, b = state.n, r = JSON.stringify({ toJSON() { return hit(1); } }); log.push(calls - a, state.n - b, r); }
console.log(rows.join("\n"));
console.log(log.join(" "), calls, state.n);
await null;
console.log(calls, state.n);
