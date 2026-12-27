// Text with characters that need two bytes: searching, cutting, copying, and as JSON.
const lines = [];
const say = (...a) => lines.push(JSON.stringify(a));
const long = "a--b\u2014c, \"d\" \\ e\n".repeat(5) + "\ud83d\ude00 half \ud83d and \ude00\u0001 end";
for (let n = 0; n < 40; n++) {
  const pad = "x".repeat(n), t = pad + "\u201c--\u201d" + pad + "--" + pad, u = pad + "--" + pad;
  say(n, t.indexOf("--"), t.indexOf("--", n + 2), t.indexOf("\u201d"), t.indexOf("-x"), t.lastIndexOf("--"), t.includes("\u201d--"), u.indexOf("\u201c"), t.indexOf("q"), t.indexOf("--", 200));
  say(t.replaceAll("--", "\u2014"), t.split("--"), t.split("\u201d"), t.split("-"), t.replace("--", "$&$`$'"));
  say(t.slice(0, n), t.slice(n + 1), t.slice(n + 4), t.slice(n, n + 1), t.substring(n + 1, n + 3), t.trim().length);
  say(pad + long.slice(n), (pad + "\ud83d\ude00").at(-1), pad + "\ud83d", [pad, "\u201c", pad].join("-"));
  say((t + u).replace(/x+/g, "."), t.match(/\S+/g), t.replace(/[\u201c\u201d]/g, '"'), t.search(/[^x]/), t.split(/\s+/), t.replace(/-+x/g, (m) => m.toUpperCase()));
  const o = JSON.parse(JSON.stringify({ t, [t]: u, list: [t, u, pad] })); say(o, o[t] === u, o.t === t, o.list[1] === u);
}
const words = (long + " \u00e9t\u00e9 \u0416\u0438\u0437\u043d\u044c").split(" ");
say(words, words.map((w) => w.toUpperCase()), words.map((w) => encodeURIComponent(w.replace(/[\ud800-\udfff]/g, ""))));

// Patterns on such text, with sets that have some, all or none of its characters.
const hide = (x) => [x, "?"].at(0);
const texts = ["ab\u201c", "a111\u00e9-ba a ba \u00c91ka\u201c", "\u2028x\u3000y\u2029z \u201cq\u201d \u0416\u0436 \u4e2d\u6587 1", "\ufeff\u00ff\u0100\u017f\u212a k K s S\uffff", "x".repeat(37) + "\u2014" + "y".repeat(21) + "<&>\"'\u2026"].map(hide);
const all = (re, t) => { const r = []; for (let i = 0; i < 9; i++) { const m = re.exec(t); r.push(m && [m.index, ...m], re.lastIndex); if (!m) break; if (m[0] === "") re.lastIndex++; } return r; };
for (const t of texts) {
  say(all(/\D/g, t), all(/[^b]/g, t), all(/\S/g, t), all(/\s/g, t), all(/(?:\D\S)*/g, t), all(/\W/g, t), all(/./g, t).length, all(/[^]/g, t).length);
  say(all(/(?!^)(?:[\D]["\d\S])*/g, t), all(/[\u2018-\u201f]/g, t), all(/[a-z\u0400-\u04ff]+/gi, t), all(/[^\u0100-\uffff]+/g, t), all(/[^\u4e2d\u0100-\uffff]{2}/gi, t));
  say(all(/^./gm, t), all(/.$/gm, t), all(/\b\w+\b/g, t), all(/\B/g, t).length, all(/k/gi, t), all(/[\u212a\u017f]/gi, t), all(/\u4e2d\u6587/g, t), all(/x{3}(?=x*\u2014)/g, t), all(/(?<=\u201c)./g, t), all(/(?<!\u0416)\u0436/g, t));
  say(t.replace(/[&<>'"]/g, (c) => "&#" + c.charCodeAt(0) + ";"), t.split(/\s*[\u3000\u2028]\s*/), t.search(/\u2026/), t.match(/(\S)\s(\S)/)?.slice(1), /[\u4e00-\u9fff]/.test(t), t.match(/[\x00-\xff]+/g), t.match(/\u{1f600}|./gu)?.length);
}
console.log(lines.join("\n"));
