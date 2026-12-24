// A constant part of a growing text stays in a vector register while a loop makes strings, whose rare paths must keep it.
const nums = [-1, 999999, 100], src = 'the quick brown';
const hash = (t) => { let h = 7; for (let i = 0; i < t.length; i++) h = Math.imul(h, 31) + t.charCodeAt(i) | 0; return h; };
function other(m, s, d, list, last) {
  return [Object.keys(d).length, list.length, hash(last), hash([...m.keys()].join()), hash([...s].join()), hash(Object.keys(d).join()), hash(list.join())].join(' ');
}
function text(m, s, d, list, last) {
  let sum = 0, out = '';
  for (let i = 1; i < 400; i++) {
    last = src.slice(i % 20 + 1) + nums[i % nums.length];
    out += `$${710}$ 9)}`;
  }
  return [sum, m.size, s.size, Object.keys(d).length, out, hash(last), hash([...m.keys()].join()), hash([...s].join()), hash(Object.keys(d).join()), hash(list.join())].join(' ');
}
const m = new Map(), s = new Set(), d = Object.create(null), list = [];
console.log(other(m, s, d, list, 'a'), text(m, s, d, list, 'a').length);
const want = '0 0 0 0 ' + '$710$ 9)}'.repeat(399);
let bad = 0;
for (let r = 0; r < 60; r++) if (!text(m, s, d, list, 'b').startsWith(want)) bad++;
console.log(bad);
// The same with objects between the pieces of the text.
const pieces = (a, b, n, list) => {
  const between = `${a}<${b}>`;
  let out = '';
  for (let i = 0; i < n; i++) {
    list.push({ i, name: `${i},${i * 7}` });
    out += between;
    if (list.length > 50) list.length = 0;
  }
  return out;
};
for (let r = 0; r < 4; r++) {
  const a = 100000 + r * 1009, b = 200000 - r * 3, t = pieces(a, b, 700 + r, list), part = String(a) + '<' + b + '>';
  if (t !== part.repeat(700 + r)) console.log('wrong', r);
}
console.log(list.length);
