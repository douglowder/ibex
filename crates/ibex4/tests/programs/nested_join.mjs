// The outer separator does not propagate. Repeated references are independent of cycles.
const row = [1, null, , 4, undefined, "𝄞"];
const inner = [2, [3, 4], 5];
const pair = [inner, inner];
inner.push(pair);
console.log([row, [row, inner], undefined, [], [null], inner, pair].join("/"));
let calls = 0;
const throws = { toString() { if (++calls === 1) throw new Error("stop"); return "ok"; } };
const nested = [[[throws]]];
try { console.log(nested.join()); } catch (e) { console.log(e.name); }
console.log(nested.join(), calls);
const again = [];
again.push({ toString() { return "{" + again.join("!") + "}"; } });
console.log([again, again].join("/"));
