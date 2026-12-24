// Random values, some alike, printed and read back; and the same texts with one character changed.
let seed = 2026; function rnd(n) { seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff; return (seed >> 8) % n; }
const NAMES = ["id", "name", "a", "b", "c", "x", "y", "tags", "", "10", "2", "007", "a longer name than sixteen", "exactly8", "exactly_sixteen!", "thirteen_char", "é", "日本", "with \"quote\"", "back\\slash", "tab\t", "nul\u0000", "__proto_", "length", "toString", "constructor", "value", "type", "\ud83d\ude00", "\ud800", "sixteen_chars_15", "seven77", "six666"];
const STRS = ["", "a", "ab", "seven77", "eight888", "nine99999", "a string of some length that goes past forty-eight characters easily", "q\"", "\\", "\n\t\r\b\f", "\u0001\u001f", "é", "ÿþ", "日本語", "😀 mixed é", "\ud800", "\udc00x", "/", "</script>", "\u2028", "\u007f\u0080", "x".repeat(47), "y".repeat(48), "z".repeat(49), "w\"".repeat(30)];
const NUMS = [0, -0, 1, -1, 12, 123, 1234, 9999, 10000, 99999, 100000, 1e6, 12345678, 99999999, 1e8, 123456789012, 1e15, 1e16, 2 ** 53, 1e21, 1.5, -2.25, 0.1, 0.000001, 1e-7, 123.456, 1 / 3, 1e300, 5e-324, NaN, Infinity, -Infinity, 2147483647, -2147483648, 4294967296, 0.5, 100.01];
function num() { const k = rnd(4); return k === 0 ? NUMS[rnd(NUMS.length)] : k === 1 ? rnd(100000) - 50000 : k === 2 ? rnd(1000000) / 1000 : rnd(1 << 22) * rnd(1 << 20) / (1 + rnd(997)); }
let calls = 0;
class P { constructor(x, y) { this.x = x; this.y = y; } get sum() { return 1; } }
class T { constructor(v) { this.v = v; } toJSON() { calls++; return this.v; } }
function val(d) {
  const k = rnd(d > 0 ? 13 : 7);
  if (k < 2) return num();
  if (k < 4) return STRS[rnd(STRS.length)];
  if (k === 4) return rnd(2) === 0;
  if (k === 5) return null;
  if (k === 6) return rnd(3) === 0 ? undefined : rnd(3) === 0 ? "a" + rnd(1000) : rnd(1000);
  if (k < 9) { const a = [], n = rnd(5); for (let i = 0; i < n; i++) a.push(val(d - 1)); return a; }
  if (k === 9) return new P(val(d - 1), val(d - 1));
  if (k === 10) return new T(val(d - 1));
  if (k === 11) { const a = [], n = rnd(6), s = shape(); for (let i = 0; i < n; i++) a.push(like(s, d - 1, rnd(5) === 0)); return a; }
  return like(shape(), d - 1, false);
}
function shape() { const n = rnd(7), s = []; for (let i = 0; i < n; i++) s.push(NAMES[rnd(NAMES.length)]); return s; }
function like(s, d, odd) { const o = {}; for (let i = 0; i < s.length; i++) if (!odd || rnd(3) !== 0) o[s[i]] = val(d); if (odd && rnd(2) === 0) o[NAMES[rnd(NAMES.length)]] = val(0); return o; }
let h = 7, bad = 0, good = 0; function add(s) { for (let i = 0; i < s.length; i++) h = (Math.imul(h, 31) + s.charCodeAt(i)) | 0; }
const GAPS = [undefined, 0, 1, 2, "\t", "--", 20];
const ODD = ["{", "}", "[", "]", ",", ":", "\"", " ", "\n", "0", "1", "-", ".", "e", "t", "n", "\\", "\u0000", "é", "日", "+", "/"];
let last = "";
for (let i = 0; i < 400; i++) {
  const v = val(4), g = GAPS[rnd(GAPS.length)], t = g === undefined ? JSON.stringify(v) : JSON.stringify(v, null, g);
  if (t === undefined) { add("undefined"); continue; }
  add(t); if (g === "--") continue; const back = JSON.parse(t); const again = JSON.stringify(back); add(again);
  if (rnd(8) === 0) { const o = JSON.stringify(back, ["id", "x", "a", "10"]); add(o === undefined ? "none" : o); }
  if (rnd(10) === 0 && back !== null && typeof back === "object") { let list = ""; for (const k of Object.keys(back)) list += k + ","; add(list); }
  for (let j = 0; j < 4 && t.length > 0; j++) {
    const at = rnd(t.length), k = rnd(4), c = ODD[rnd(ODD.length)];
    const m = k === 0 ? t.slice(0, at) + t.slice(at + 1) : k === 1 ? t.slice(0, at) + c + t.slice(at) : k === 2 ? t.slice(0, at) + c + t.slice(at + 1) : t.slice(0, at);
    let r = "error"; try { const w = JSON.stringify(JSON.parse(m)); r = w; good++; } catch (e) { if (!(e instanceof SyntaxError)) r = "wrong error " + e; bad++; }
    add(r); if (r !== "error") last = r;
  }
  if (i % 40 === 0) console.log(i, h, bad, good, calls, last.length, t.slice(0, 60));
}
console.log(h, bad, good, calls);
