// Objects of built-in classes can be given ways of their own to be turned into text or a number.
const say = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ": " + e.message); } };
const a = [1]; a.toString = () => "own"; say(() => String(a)); say(() => `${a}`); say(() => a + ""); say(() => a.toString()); say(() => [a, 2].join("-")); say(() => [[a], 3] + "!");
const m = new Map(); m.toString = () => "mine"; say(() => String(m)); say(() => m + "!"); say(() => m * 2);
const v = [2]; v.valueOf = () => 7; say(() => v + 1); say(() => v * 2); say(() => `${v}`); say(() => v > 6); say(() => v == 7);
const s = new Set([1]); s.valueOf = () => 3; s.toString = () => "three"; say(() => s + 1); say(() => `${s}`); say(() => s - 1);
const w = [3]; w.toString = () => ({}); say(() => `${w}`); w.valueOf = () => "last"; say(() => `${w}`); w.valueOf = 5; say(() => w + ""); w.toString = 6; say(() => w + "");
const f = () => 1; f.toString = () => "eff"; say(() => String(f)); say(() => f + ""); f.valueOf = () => 41; say(() => f + 1); say(() => +f);
class C { static toString() { return "class C"; } static valueOf() { return 9; } } say(() => `${C}`); say(() => C + 1); class D extends C {} say(() => `${D}`);
const o = { toString: Object.prototype.toString }; say(() => `${o}`); const j = { toString: Array.prototype.join, length: 2 }; say(() => typeof j.toString);
const e = new Error("m"); e.toString = () => "error"; say(() => `${e}`); say(() => e + 1);
const p = Promise.resolve(1); p.toString = () => "later"; say(() => p + ""); const r = /a/g; r.toString = () => "pattern"; say(() => `${r}`); say(() => r + r);
let n = 0; const list = []; list.valueOf = () => ++n; for (let i = 0; i < 5; i++) list + 0; say(() => n);
const box = { v: 1 }; const t = [0]; t.toString = () => { box.v++; return "t"; }; const before = box.v; const text = `${t}`; say(() => before + text + box.v);
