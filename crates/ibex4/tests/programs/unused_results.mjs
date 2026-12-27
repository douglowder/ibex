// Methods of mixed values whose results nobody uses.
const pick = (i) => [[3, 1, 2], "text", { splice() { return "own"; }, slice: () => "s", push(x) { this.got = x; }, sort() {}, set() {}, add() {}, test() {}, map(f) { f(1); } }, new Map([[1, 2]]), new Set([1]), /x/g, 5][i % 7];
const seen = [];
for (let i = 0; i < 14; i++) {
  const x = pick(i);
  const attempt = (f) => { try { f(); seen.push("ok"); } catch (e) { seen.push(e.name); } };
  attempt(() => { x.splice(0, 1); });
  attempt(() => { x.slice(1); });
  attempt(() => { x.push(9); });
  attempt(() => { x.sort(); });
  attempt(() => { x.set(4, 5); });
  attempt(() => { x.add(6); });
  attempt(() => { x.test("axa"); });
  attempt(() => { x.map((y) => seen.push(y)); });
  attempt(() => { x.toString(); });
  attempt(() => { x.at(0); });
  attempt(() => { x.reverse(); });
  attempt(() => { x.pop(); });
  attempt(() => { x.shift(); });
  attempt(() => { x.unshift(1, 2); });
  attempt(() => { x.concat([1]); });
  attempt(() => { x.delete(1); });
  attempt(() => { x.clear(); });
  attempt(() => { x.forEach((y) => { seen.push(typeof y); }); });
  attempt(() => { x.fill(0); });
  attempt(() => { x.trim(); });
  attempt(() => { x.toFixed(1); });
  seen.push(typeof x === "object" && !(x instanceof RegExp) ? JSON.stringify(x instanceof Map || x instanceof Set ? [...x] : x) : String(x), x.lastIndex ?? "-");
}
console.log(seen.join(" "));
