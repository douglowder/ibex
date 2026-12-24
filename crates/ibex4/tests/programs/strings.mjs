// Text: building, searching, slicing, and characters outside Latin-1.
let s = ""; for (let i = 0; i < 300; i++) s += i; console.log(s.length, s.slice(0, 20), s.slice(-5), s.charCodeAt(100));
const t = "Hello, World"; console.log(t.length, t[0], t[20], t.at(-1), t.charAt(4), t.charAt(99) === "", t.charCodeAt(1), t.charCodeAt(99), t.codePointAt(0));
console.log(t.indexOf("o"), t.indexOf("o", 5), t.lastIndexOf("o"), t.indexOf("zz"), t.includes("World"), t.startsWith("Hell"), t.endsWith("ld"), t.startsWith("W", 7));
console.log(t.slice(7), t.slice(-5, -1), t.substring(5, 2), t.substring(3), t.toUpperCase(), t.toLowerCase(), t.split(", "), t.split(""), t.split(","), t.split("x"), "a,b,,c,".split(","), "abc".split("", 2));
console.log("  x y ".trim() + "|", "  x ".trimStart() + "|", "  x ".trimEnd() + "|", "ab".repeat(3), "5".padStart(3, "0"), "5".padEnd(4, "ab"), "x".padStart(1));
console.log("a-b-c".replace("-", "+"), "a-b-c".replaceAll("-", "+"), "abc".concat("d", 1, null), "abc" + 1 + 2.5 + true + null + undefined, 1 + 2 + "3");
console.log("é" + "ü", "日本語".length, "日本語"[1], "日本語" + "abc", "😀".length, "😀".codePointAt(0), [..."a😀b"].length, "日本語".slice(1), "naïve".toUpperCase());
console.log(String.fromCharCode(72, 105, 8364), `sum ${1 + 1} and ${"x".repeat(2)} ${[1, 2]} ${{}}`, `line
two`, 'q"q', "tab\tx", "\u{1F600}", "\x41");
console.log("a" < "b", "a" < "B", "abc" < "abd", "ab" < "abc", "a" === "a" + "", "é" > "z", "b".localeCompare("a"), "a".localeCompare("b"), "a".localeCompare("a"));
function count(text) { const m = {}; for (const c of text) m[c] = (m[c] || 0) + 1; return m; }
console.log(count("mississippi"));
function rev(x) { let r = ""; for (let i = x.length - 1; i >= 0; i--) r += x[i]; return r; }
console.log(rev("abcdef"), rev(rev(s)) === s);
const parts = []; for (let i = 0; i < 5; i++) parts.push("p" + i); console.log(parts.join("-"), parts.join(), [1, null, undefined, "x"].join("/"));
function words(x) { let n = 0, inside = false; for (let i = 0; i < x.length; i++) { const c = x.charCodeAt(i); const w = c >= 97 && c <= 122; if (w && !inside) n++; inside = w; } return n; }
console.log(words("the quick brown fox  jumps"));
let k = "key"; k += 1; const o = { key1: "found" }; console.log(o[k], o["key" + 2]);
switch ("ab" + "c") { case "abd": console.log("no"); break; case "abc": console.log("yes"); break; default: console.log("default"); }
console.log(typeof "x", typeof 1, typeof true, typeof undefined, typeof null, typeof {}, typeof [], typeof (() => 1));
console.log("%", "a\\b", JSON.stringify("a\"b\\c\n\u0001é"), "abc".length === 3, !"", !"0", "x" && "y", "" || "z", null ?? "n", "" ?? "n");
let deep = "x"; for (let i = 0; i < 5000; i++) deep = deep + "y"; console.log(deep.length, deep.charCodeAt(4999));
let left = "x"; for (let i = 0; i < 5000; i++) left = "z" + left; console.log(left.length, left.indexOf("x"));

// Lists are laid out by how wide their items look.
for (const x of ['日本😀', '日本', '😀', '\ude00', 'é', 'e\u0301', '\u200b', '👨‍👩‍👧', '\u0001', 'ａ', 'ﾊ', '한', '→', '☃️', '☃', '🇫🇷', '\u00ad', '…']) console.log([x, 'aa', 'aa', 'aa', 'aa', 'aa', 'aa', 'aa', 'aa', 'aa', 'aa', 'aa', 'aa', 'aa']);
