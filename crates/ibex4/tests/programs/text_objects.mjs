// Objects around texts, which `new String` makes and Hono's `raw` uses.
const hide = (x) => [x, "?"].at(0);
const raw = (value, callbacks) => { const s = new String(value); s.isEscaped = true; s.callbacks = callbacks; return s; };
const a = raw(hide("<b>x</b>"));
console.log(typeof a, a instanceof String, a.length, a.isEscaped, a.callbacks, `${a}`, a + "!", "!" + a, a == "<b>x</b>", a === "<b>x</b>", String(a), a.toString(), a.valueOf());
console.log(a.toUpperCase(), a.slice(1, 3), a.indexOf("x"), a.replace("x", "y"), a.split(">"), a.includes("b"), [...a].length, a.concat(1, a), a.charAt(1), a.charCodeAt(1), a.at(-1));
console.log(JSON.stringify(a), JSON.stringify({ a, b: [a] }), Object.prototype.toString.call(a), a.constructor === String, a.constructor.name);
console.log(a);
console.log([a, new String(hide("it's"))], { t: new String(hide("q")) });
console.log(new String().length, new String(undefined).toString(), new String(null) + "", new String(12) + 1, new String(hide([1, 2])).length);
console.log(Object.getPrototypeOf(a) === String.prototype, a.hasOwnProperty("isEscaped"), "isEscaped" in a, "length" in a, a.missing);
const list = ["a", raw("b"), 3, null, raw("c", [1])];
console.log(list.map((x) => (typeof x === "object" && x?.isEscaped ? "raw " + x : typeof x)).join());
console.log(list.join("-"), [raw("b"), raw("a")].sort().join(), ["<b>x</b>"].includes(a), new Set([a, a]).size, "x".concat(a), "<b>x</b>".startsWith(a), parseInt(new String("12px")), +new String("5") + 1, new String("b") > new String("a"));
try { new String(Symbol("s")); } catch (e) { console.log(e.name); }
let n = 0; for (const c of a) n += c.charCodeAt(0); console.log(n);
class Tag extends String { wrap() { return `[${this}]`; } get first() { return this.charAt(0); } }
const t = new Tag(hide("hello")); console.log(t.wrap(), t.first, t.length, t instanceof String, t instanceof Tag, t + "", t.constructor === Tag, JSON.stringify([t]));
console.log(Object.isFrozen(a), a ? 1 : 2, !a, a && a.length, Array.isArray(a), a?.trim().length);
const m = new Map([[a, 1]]); console.log(m.get(a), m.get("<b>x</b>"), /b/.test(a), a.match(/x/)?.index, a.search("x"));

// As JSON, alone and with a function.
console.log(JSON.stringify([new String("a\nb")]), JSON.stringify({ s: new String("a\nb") }, (k, v) => v));
