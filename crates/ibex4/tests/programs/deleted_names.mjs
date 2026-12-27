const hide = (x) => [x, "?"].at(0);
// Deleted between being listed and being read, under one of two names that nothing else mentions.
function few(text, first) {
  const d = JSON.parse(text), out = [], k = first ? "y" : "z";
  for (const n in d) { if (n !== "x") delete d[k]; out.push(n + " " + typeof d[n]); }
  return out.join(", ");
}
console.log(few('{"x":1,"y":2,"z":3}', true)); console.log(few('{"x":1,"y":2,"z":3}', false)); console.log(few(hide('{"x":1,"w":2}'), false));
function one(text) {
  const d = JSON.parse(text), out = [];
  for (const n in d) { if (n !== "x") delete d.y; out.push(n + " " + typeof d[n]); }
  return out.join(", ");
}
console.log(one('{"x":1,"y":2,"z":3}'), one(hide('{"y":1}')));
function number(list, i) {
  const d = {}, out = [];
  for (const x of list) d[x] = 1;
  for (const n in d) { if (n !== "0") delete d[i]; out.push(n + " " + typeof d[n]); }
  return out.join(", ");
}
console.log(number([0, 1, 2, 3], 2), number(["a", 1, "b"], 1), number([], 1));
function other(list, i) {
  const d = {}, out = [];
  for (const x of list) d[x] = 1;
  for (const n in d) { if (n !== "0") delete d[i]; const v = d[n]; out.push(n + " " + (v === undefined ? "gone" : v + 1)); }
  return out.join(", ");
}
console.log(other(["true", "false", 0, "null"], true), other(["undefined", "null", "NaN", "Infinity", "-1", "1.5"], undefined), other(["undefined", "null", "NaN"], null));
function fewOf(list, first) {
  const d = {}, out = [], k = first ? "y" : "z";
  for (const x of list) d[x] = 1;
  for (const n in d) { if (n !== "x") delete d[k]; const v = d[n]; out.push(n + " " + (v === undefined ? "gone" : v + 1)); }
  return out.join(", ");
}
console.log(fewOf(["x", "y", "z"], true)); console.log(fewOf(["x", "y", "z"], false)); console.log(fewOf(hide(["w"]), false));
function oneOf(list) {
  const d = {}, out = [];
  for (const x of list) d[x] = 1;
  for (const n in d) { if (n !== "x") delete d.y; const v = d[n]; out.push(n + " " + (v === undefined ? "gone" : v + 1)); }
  return out.join(", ");
}
console.log(oneOf(["x", "y", "z"]), oneOf(hide(["y"])));
function keysOf(list, first) {
  const d = {}, out = [], k = first ? "y" : "z";
  for (const x of list) d[x] = 1;
  for (const n of Object.keys(d)) { delete d[k]; const v = d[n]; out.push(n + " " + (v === undefined ? "gone" : v + 1)); }
  return out.join(", ");
}
console.log(keysOf(["x", "y", "z"], true)); console.log(keysOf(["x", "y", "z"], false)); console.log(keysOf(hide(["w"]), false));
class Made { constructor(list) { for (const x of list) this[x] = 1; } toText() { return "text"; } drop(k) { delete this[k]; } read() { const out = []; for (const n in this) { if (n !== "x") this.drop(n === "z" ? "toText" : "y"); const v = this[n]; out.push(n + " " + (typeof v === "function" ? "method" : v === undefined ? "gone" : v + 1)); } return out.join(", "); } }
console.log(new Made(["x", "y", "z"]).read(), new Made(["x", "toText", "y"]).read(), new Made(["z", "toText"]).read());
// The same with keys that aren't texts.
function gone(list, k) {
  const d = {}, out = [];
  for (const x of list) d[x] = 1;
  for (const n in d) { if (n !== "x") delete d[k]; const v = d[n]; out.push(n + " " + (v === undefined ? "gone" : v + 1)); }
  return out.join(", ");
}
const text = (s) => hide(s).split("").reverse().reverse().join("");
console.log(gone(["x", "true", "y"].map(text), hide(true))); console.log(gone(["x", "false", "true"].map(text), hide(true)));
function empty(list, k) {
  const d = {}, out = [];
  for (const x of list) d[x] = 1;
  for (const n in d) { if (n !== "x") delete d[k]; const v = d[n]; out.push(n + " " + (v === undefined ? "gone" : v + 1)); }
  return out.join(", ");
}
console.log(empty(["x", "null", "undefined"].map(text), null)); console.log(empty(["undefined", "null", "x"].map(text), hide(undefined)));
function count(list, k) {
  const d = {}, out = [];
  for (const x of list) d[x] = 1;
  for (const n in d) { if (n !== "x") delete d[k]; const v = d[n]; out.push(n + " " + (v === undefined ? "gone" : v + 1)); }
  return out.join(", ");
}
console.log(count(["x", "7", "8"].map(text), hide(7))); console.log(count(["NaN", "7", "8", "x"].map(text), NaN)); console.log(count(["-1", "7", "8", "x"].map(text), hide(-1)));
function mixed(list, k) {
  const d = {}, out = [];
  for (const x of list) d[x] = 1;
  for (const n in d) { if (n !== "x") delete d[k]; const v = d[n]; out.push(n + " " + (v === undefined ? "gone" : v + 1)); }
  return out.join(", ");
}
console.log(mixed(["x", "7", "null", "ab"].map(text), hide(7))); console.log(mixed(["x", "7", "null", "ab"].map(text), null)); console.log(mixed(["x", "7", "ab"].map(text), "ab"));
