// Pieces of a text that's known, in a part of a function that is looked at once for each name.
const parts = { before: "\n  ", between: ": ", after: "a,b" };
function sizes(o) {
  const out = {};
  for (const k in o) {
    const lines = parts.before.split("\n"), more = "x|y|z".split("|");
    if (k === "after") out[k] = o[k].split(",").length + lines[lines.length - 1].length;
    else out[k] = lines.length + more.length + o[k].length;
    more.push(k);
    out[k] += more.join("").length;
  }
  return out;
}
console.log(JSON.stringify(sizes(parts)), JSON.stringify(sizes({ q: "12", after: "1,2,3" })));
// Pieces of a text that's known, if it isn't something else.
const css = "a;b\nc";
class Input { constructor(css, more) { if (more) this.css = css.toString(); if (more) this.other = more; } }
function lines(input) { const l = input.css.split("\n"); let n = 0; for (const x of l) n += x.length + 1; l.push("new"); return [n, l.length, l[0], l[0] === "a;b", l.join("|")]; }
console.log(lines(new Input(css, 1)));
try { console.log(lines(new Input(css, 0))); } catch (e) { console.log(e instanceof TypeError); }
console.log(new Input(css, 1).css.split(";").map((x) => x.length));
