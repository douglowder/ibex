// Objects of several hundred bytes up to a few thousand among many small ones, some of which stay. There's room between
// those that stay, but none for the larger ones.
const rnd = ((s) => () => { s = Math.imul(s, 1103515245) + 12345 | 0; return (s >>> 8) / 16777216; })(5);
const sum = (s) => { let h = 7; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return h; };
const kept = [], sizes = [30, 260, 300, 700, 2000, 5000, 7900, 8100, 9000];
let total = 0;
for (let round = 0; round < 40; round++) {
  // Small ones, every ninth of which stays.
  for (let i = 0; i < 400; i++) { const o = { i, t: [i, round], s: 'n' + i }; if (i % 9 === 0) kept[(round * 45 + i / 9) % 900] = o; }
  // Texts, lists and tables of all sizes, which refer to small ones made just before.
  const some = [];
  for (const n of sizes) {
    const text = String.fromCharCode(97 + round % 26).repeat(n) + round;
    const list = Array.from({ length: n >> 3 }, (_, i) => i % 5 ? i : { i, round });
    const numbers = new Float64Array(n >> 3).fill(round + 0.5), map = new Map(list.slice(0, 40).map((x, i) => [i, x]));
    some.push({ text, list, numbers, map, wide: 'λ' + text.slice(0, n >> 1) });
  }
  if (round % 4 === 0) kept[900 + round] = some;
  // Ones that shrink after they were made, as texts and lists do that turn out shorter.
  let grown = ''; for (let i = 0; i < 90; i++) grown += 'ab' + i; kept[950 + round] = grown;
  const less = Array.from({ length: 600 }, (_, i) => ({ i })); less.length = 90; kept[1000 + round] = less;
  kept[1050 + round] = less.filter((x) => x.i % 3 === 0).map((x) => 'x' + x.i).join(',');
  for (const x of some) total = (total * 31 + sum(x.text) + x.list.length + x.list[0].round + x.numbers.at(-1) * 2 + x.map.size + sum(x.wide)) | 0;
}
let all = 0;
for (const x of kept) {
  if (!x) continue;
  if (typeof x === 'string') all = (all * 31 + sum(x)) | 0;
  else if (!Array.isArray(x)) all = (all * 31 + x.i + x.t[1] + sum(x.s)) | 0;
  else if (x[0].text) for (const y of x) all = (all * 31 + sum(y.text) + sum(y.wide) + y.list.reduce((s, z) => s + (z.i ?? z), 0) + y.numbers.reduce((s, z) => s + z, 0) + [...y.map.keys()].length) | 0;
  else all = (all * 31 + x.length + x[89].i + x[0].i) | 0;
}
console.log(total, all, kept.length);
