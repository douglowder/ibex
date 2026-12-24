// The last characters of texts that are still growing, which are read without writing the whole out.
const rnd = ((s) => () => { s = Math.imul(s, 1103515245) + 12345 | 0; return (s >>> 8) / 16777216; })(11);
const sum = (s) => { let h = 7; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return h; };
const pieces = ['a', 'bc', 'def', ' ', '\n', 'x'.repeat(20), 'y'.repeat(70), 'zeta-'.repeat(60), '', 'q', '9'], wides = [...pieces, 'λ', '→→', '😀', 'ж'.repeat(40)];
let ends = 0, log = [];
// Every way of asking, after every step.
function ask(s) {
  const n = s.length;
  if (!n) return;
  const last = s[n - 1], c = s.charCodeAt(n - 1), two = s[n - 2], d = s.charCodeAt(n - 2), third = s.charAt(n - 3);
  if (last !== s.at(-1) || c !== last.charCodeAt(0)) ends += 1000;
  if (s.endsWith(last)) ends++;
  if (s.endsWith('zeta-')) ends += 2;
  if (s.slice(-1) === last) ends += 3;
  if (s.slice(-3).endsWith(s.slice(-2))) ends += 5;
  if (two === '\n' || third === ' ') ends += 7;
  if (d > 255 || Number.isNaN(d)) ends += 11;
  if (s.endsWith('→→')) ends += 13;
  if (s.at(-20) === 'x' || s.slice(-64, -60) === 'yyyy') ends += 17;
  ends = (ends * 31 + c + s.slice(-70).length + s.slice(-17).length + (s.codePointAt(n - 2) ?? 0)) | 0;
}
for (const list of [pieces, wides]) {
  for (let round = 0; round < 12; round++) {
    let s = '', t = 'start';
    for (let i = 0; i < 120; i++) {
      const p = list[rnd() * list.length | 0];
      if (rnd() < 0.1) t = s;
      if (rnd() < 0.1) s = p + s; else s += p;
      if (rnd() < 0.05) s = t + s;
      if (s.length > 6000) s = s.slice(-40);
      ask(s); if (i % 7 === 0) ask(t);
      if (rnd() < 0.02) ends += s.indexOf('def');
    }
    log.push(s.length, sum(s), t.length, sum(t), ends);
  }
}
console.log(log.join(' '));
// The old text of one that has gone on growing in the same buffer.
{ let s = ''; const old = []; for (let i = 0; i < 300; i++) { s += String.fromCharCode(97 + i % 26); if (i % 50 === 20) old.push(s); } console.log(old.map((t) => t.at(-1) + t[t.length - 2] + t.slice(-3) + t.endsWith('rstu') + t.length).join(' ')); }
// Written as printers write: only add a separator where there's none.
{ let out = ''; for (let i = 0; i < 400; i++) { if (out.length && out[out.length - 1] !== '\n' && i % 3 === 0) out += '\n'; if (!out.endsWith('  ')) out += ' '; out += i; if (out.charCodeAt(out.length - 1) === 57) out += ';'; if (out.slice(-2) === '0;') out += '!'; } console.log(out.length, sum(out)); }
// Known texts, short ones, none at all, and positions that aren't there.
{ const none = [''][0], one = ['k'][0], few = ['abc'][0]; console.log(none.at(-1), none.slice(-1) === '', none[none.length - 1], none.charCodeAt(none.length - 1), one.at(-1), one.at(-2), few.at(-3), few.at(-4), few.slice(-9), few.slice(-2), few[few.length - 4], few.charAt(few.length - 3), 'abc'.at(-1), 'abc'.slice(-2), ''.endsWith(''), few.endsWith(''), few.endsWith('abc'), few.endsWith('xabc'), few.endsWith('c', 3), few.endsWith('b', 2)); }
