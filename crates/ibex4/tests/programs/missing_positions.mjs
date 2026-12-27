// Positions in a text that are numbers, or missing, or something else.
const q = (x) => (typeof x === "string" ? JSON.stringify(x) : Object.is(x, -0) ? "-0" : String(x));
const texts = ["", "a", "hello world", "żółć and 日本", "𝒳y𝒵"];
const places = [undefined, 0, 1, 3, -2, 100, 2.7, NaN, -0, Infinity];
const maybe = (i) => (i < places.length ? places[i] : undefined);
const wild = [null, "2", true, { valueOf: () => 1 }, [3], undefined, 2];
let out = [];
for (const t of texts) {
  for (let i = 0; i < places.length; i++) {
    const p = maybe(i);
    out.push(t.charCodeAt(p), t.codePointAt(p), t.charAt(p), t.at(p), t.slice(p), t.substring(p), t.substr(p));
    for (const n of [maybe(i + 1), maybe(i + 5)]) out.push(t.slice(p, n), t.substring(p, n), t.substr(p, n));
    out.push(t.indexOf("o", p), t.includes("a", p), t.startsWith("lo", p), t.indexOf("", p));
  }
  console.log(out.map(q).join(" "));
  out = [];
  for (const w of wild) out.push(t.charCodeAt(w), t.charAt(w), t.at(w), t.slice(w), t.slice(w, 4), t.slice(1, w), t.substring(w, 5), t.indexOf("l", w), t.startsWith("l", w));
  console.log(out.map(q).join(" "));
  out = [];
}
// As in a tokenizer: the end is only known if there was one.
function words(css) {
  const found = [];
  let pos = 0, end;
  for (;;) {
    end = undefined;
    for (let i = pos; i < css.length; i++) if (css.charCodeAt(i) === 32) { end = i; break; }
    found.push(css.slice(pos, end) + "/" + css.charCodeAt(end));
    if (end === undefined) return found.join();
    pos = end + 1;
  }
}
console.log(words("a bc  def g"), words(""), words(" "));
let order = [];
const ask = (n, v) => ({ valueOf: () => (order.push(n), v) });
console.log("abcdef".slice(ask("from", 1), ask("to", 3)), "abcdef".substring(ask("x", 4), ask("y", 2)), order.join());
