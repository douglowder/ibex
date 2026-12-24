// Text that grows in place, with characters of one byte and of two.
let seed = 77;
const random = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;
const codes = [65, 97, 48, 233, 255, 256, 0x3b1, 0x4e2d, 0xffff, 0xd83d, 0xde00, 10, 0];
const pick = (list) => list[random(list.length)];
const hash = (s) => { let h = 7; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return h; };
const byCode = (n, list) => { let s = ''; for (let i = 0; i < n; i++) s += String.fromCharCode(pick(list)); return s; };
const pairs = (n) => { let s = ''; for (let i = 0; i < n; i++) s += i % 7 ? 'x' : String.fromCharCode(0xd83d, 0xde00 + (i % 60)); return s; };
const mixed = (n, k) => { let s = ''; for (let i = 0; i < n; i++) s += i % k ? 'abc' + i : '→' + i + 'é'; return s; };
const pieces = ['', 'a', 'ab', 'é', '→', 'plain text that is a little longer than sixteen', 'ελληνικά', '日本語テキスト', 12, 3.5, null, true];
const various = (n) => { let s = ''; for (let i = 0; i < n; i++) s += pick(pieces); return s; };
const many = (n) => { let s = ''; for (let i = 0; i < n; i++) s += `${pick(pieces)}-${String.fromCharCode(200 + i)}${i}${pick(pieces)};`; return s; };
const keep = (n) => { const seen = []; let s = ''; for (let i = 0; i < n; i++) { s += i % 3 ? '→' : 'ab'; if (i % 10 === 0) seen.push(s); } seen.push(s); return seen.map(hash).join() + seen.map((x) => x.length).join(); };
const looked = (n) => { let s = '', k = 0; for (let i = 0; i < n; i++) { s += String.fromCharCode(900 + (i % 40)); if (s.length % 25 === 0) k += s.charCodeAt(s.length - 3); } return k + hash(s); };
for (const n of [0, 1, 2, 7, 47, 48, 49, 50, 96, 97, 130, 300, 1000, 5000]) {
  const all = [byCode(n, codes), byCode(n, [65, 66]), byCode(n, [0x3b1, 0x3b2]), byCode(n, [255, 256]), pairs(n), mixed(n, 5), mixed(n, 60), mixed(n, 2), various(n), many(n % 1000)];
  console.log(n, all.map((s) => s.length + ':' + hash(s)).join(' '), all[0] === [...all[0]].join(''), keep(Math.min(n, 400)).length, hash(keep(Math.min(n, 400))), looked(n));
}
const sum = (s) => { let n = 0; for (const c of s) n += c.codePointAt(0); return n; };
console.log(sum('aé→😀z'), sum(pairs(40)), sum(byCode(60, codes)));
const caught = (n) => { let s = '→'; try { for (let i = 0; i < n; i++) { s += String.fromCharCode(300 + i); if (i === 70) throw new Error('at ' + i); } } catch (e) { return e.message + s.length + hash(s); } return s.length; };
console.log(caught(50), caught(100));
