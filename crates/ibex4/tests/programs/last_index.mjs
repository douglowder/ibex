// `lastIndex`, read and written directly.
const say = (...x) => console.log(x.map((y) => (Object.is(y, -0) ? "-0" : typeof y === "object" && y !== null ? "object" : typeof y + ":" + String(y))).join(" "));
const word = /[a-z]+/g, sticky = /\d/y, plain = /b/, folded = /É/giu;
const text = "one two three 4 five";
const all = [];
while (word.test(text)) all.push(word.lastIndex);
say(all.join(), word.lastIndex);
word.lastIndex = 4;
say(word.test(text), word.lastIndex);
// Positions that are computed, and maybe missing.
let next;
for (const at of [undefined, 3, 8, 13, 19, 20, 21, -1, 1e10, 2.5, NaN]) {
  word.lastIndex = at + 1;
  const before = word.lastIndex;
  const m = word.exec(text);
  next = m ? m.index : undefined;
  say(before, m ? m[0] : null, next, word.lastIndex);
}
word.lastIndex = -0;
say(word.lastIndex, word.test("a"), word.lastIndex);
// Everything else that can be written.
let asked = 0;
const odd = [null, undefined, "4", true, { valueOf: () => (asked++, 4) }, "x", [8], 7.9];
for (const x of odd) {
  word.lastIndex = x;
  say(word.lastIndex === x, word.test(text), word.lastIndex, asked);
}
plain.lastIndex = "kept";
say(plain.test("abc"), plain.lastIndex, plain.exec("abc").index, plain.lastIndex);
sticky.lastIndex = 14;
say(sticky.test(text), sticky.lastIndex, sticky.test(text), sticky.lastIndex);
// What methods of texts do to it.
word.lastIndex = 5;
say(text.match(word).length, word.lastIndex);
word.lastIndex = 5;
say(text.replace(word, "-"), word.lastIndex);
word.lastIndex = 5;
say(text.replaceAll(word, (m) => m.length + ":" + word.lastIndex), word.lastIndex);
word.lastIndex = 5;
say([...text.matchAll(word)].length, word.lastIndex);
word.lastIndex = 5;
say(text.search(word), word.lastIndex, text.split(word).length, word.lastIndex);
folded.lastIndex = 1;
say("éÉé".replace(folded, "e"), folded.lastIndex);
// A loop that reads it before and after a method that sets it back.
let seen = "";
for (let i = 0; i < 3; i++) {
  word.lastIndex = i + 2;
  const a = word.lastIndex;
  "zz".match(word);
  seen += a + "/" + word.lastIndex + " ";
}
say(seen);
// Frozen, missing, and of several patterns.
const fixed = Object.freeze(/q/);
for (const run of [() => (fixed.lastIndex = 1), () => fixed.test("q"), () => (maybe(3).lastIndex = 1), () => maybe(3).lastIndex]) {
  try {
    say(run());
  } catch (e) {
    say(e.constructor.name, e.message);
  }
}
function maybe(i) {
  return [word, sticky, plain, undefined][i];
}
for (let i = 0; i < 3; i++) {
  maybe(i).lastIndex = i;
  say(maybe(i).lastIndex, Object.keys(maybe(i)).length);
}
const held = [];
for (let i = 0; i < 50; i++) held.push(/x/g);
for (let i = 0; i < 50; i++) held[i].lastIndex = { valueOf: () => i % 3, big: "x".repeat(100) + i };
let junk = [];
for (let i = 0; i < 20000; i++) junk.push({ i, s: "y" + i });
say(held.filter((r) => r.test("xxx")).length, held.map((r) => r.lastIndex).join(""), junk.length);
