// Searching, replacing, comparing parts in place, and walking text with pairs.
let seed = 11;
const random = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;
const show = (...a) => console.log(a.map((x) => (Object.is(x, -0) ? '-0' : JSON.stringify(x) ?? String(x))).join(' '));
const text = (n, k = 3) => { let s = ''; for (let i = 0; i < n; i++) s += 'abcdefghij'[random(k)]; return s; };
let h = 0;
const note = (x) => { for (const c of String(x)) h = (h * 31 + c.charCodeAt(0)) | 0; };
// Every length and place, against the slow and obvious way.
for (let k = 0; k < 3000; k++) {
  const t = text(random(90)), x = text(1 + random(5)), from = random(12) - 2;
  let want = -1, last = -1, n = 0;
  for (let i = Math.max(from, 0); i + x.length <= t.length; i++) { let same = true; for (let j = 0; j < x.length; j++) if (t[i + j] !== x[j]) { same = false; break; } if (same) { want = i; break; } }
  for (let i = 0; i + x.length <= t.length; i++) { let same = true; for (let j = 0; j < x.length; j++) if (t[i + j] !== x[j]) { same = false; break; } if (same) { last = i; n++; } }
  if (t.indexOf(x, from) !== want || t.lastIndexOf(x) !== last || t.includes(x) !== (last >= 0)) show('wrong', t, x, from, want, t.indexOf(x, from), last, t.lastIndexOf(x));
  const y = text(random(4), 10);
  let out = '';
  for (let i = 0; i < t.length;) { let same = i + x.length <= t.length; for (let j = 0; same && j < x.length; j++) same = t[i + j] === x[j]; if (same) { out += y; i += x.length; } else out += t[i++]; }
  if (t.replaceAll(x, y) !== out || t.split(x).join(y) !== out) show('wrong', t, x, y, out, t.replaceAll(x, y));
  if (t.replace(x, y) !== (last < 0 ? t : t.slice(0, t.indexOf(x)) + y + t.slice(t.indexOf(x) + x.length))) show('wrong first', t, x, y, t.replace(x, y));
  note(n); note(out);
}
show(h);
show('aba'.replaceAll('a', ''), 'a'.replace('a', ''), 'ab'.replace('b', ''), 'ab'.replaceAll('ab', 'x'), 'x-y-z'.replaceAll('-', '$&$&'), 'x-y'.replace('-', '$`$\''), 'x-y'.replace('-', '$$'), 'abc'.replaceAll('', '.'), 'abc'.replace('', '.'), 'é-ü'.replace('-', '→'), '→→'.replaceAll('→', 'a'), 'undefined'.replace(undefined, null), 'a1b1'.replaceAll(1, 2), 'aaa'.replaceAll('aa', 'b'));
const words = ['if', 'else', 'while', 'é', 'function', 'return', 'instanceof', 'a', '', 'sixteen_chars_ab', 'seventeen_chars_a', 'мир'];
const source = 'if (a) return else while function instanceof sixteen_chars_ab seventeen_chars_abc é мир ';
const wide = source + '→';
for (const s of [source, wide, 'if', '', 'a']) {
  const l = [];
  for (let i = -3; i < s.length + 3; i++) {
    if (s.slice(i, i + 2) === 'if') l.push(i);
    if (s.slice(i, i + 1) === 'e') l.push(i);
    if (s.slice(i, i + 8) === 'function') l.push(i);
    if (s.slice(i, i + 10) === 'instanceof') l.push(i);
    if (s.slice(i, i + 16) === 'sixteen_chars_ab') l.push(i);
    if (s.slice(i, i + 17) === 'seventeen_chars_a') l.push(i);
    if (s.slice(i, i + 3) === 'мир') l.push(i);
    if (s.slice(i, i + 1) === 'é') l.push(i);
    if (s.slice(i) === '') l.push('end');
    if (s.slice(i) === '→') l.push('last');
    if (s.slice(i, 3) !== 'if ') l.push('-');
    if (s.substring(i, i + 4) === 'else') l.push(i);
    if (s.substr(i, 5) === 'while') l.push(i);
    if (s.startsWith('return', i)) l.push(i);
    if (s.startsWith('', i)) l.push('0');
    if (s.startsWith('é', i)) l.push(i);
    if (s.startsWith('sixteen_chars_ab', i)) l.push(i);
    if (s.startsWith('seventeen_chars_a', i)) l.push(i);
    if (s.startsWith('мир', i)) l.push(i);
    for (const w of words) {
      if (s.slice(i, i + w.length) === w) l.push(w.length);
      if (w === s.slice(i, i + 4)) l.push('w');
      if (s.startsWith(w, i)) l.push(w.length);
      if (s.slice(i, -2) !== w) l.push('n');
    }
    switch (s.slice(i, i + 3)) { case 'if ': l.push('A'); break; case 'whi': l.push('B'); break; case 'мир': l.push('C'); break; case '': l.push('D'); break; }
    const p = s.slice(i, i + 4);
    if (p === 'else' || p === 'whil') l.push(p);
  }
  show(l);
}
// Lengths of what may not be text, and tests on it.
const list = [undefined, 'abc', 5, 'de', null, [1, 2], { length: 9 }];
for (const a of list) for (const b of list) {
  const c = a + b;
  show(c.length, /[a-c]/.test(c), /u/.test(a), typeof c === 'string' ? c[0] : 0);
}
for (const a of list) { try { show(a.length); } catch (e) { show(e.message); } }
// Text with pairs, and halves of them.
for (const s of ['a😀b', '😀😀', '\ud83d', '\ud83da', 'a\ude00', 'мир', 'é', '', '🎉', 'x🎉'.repeat(30)]) {
  let a = 0, b = 0;
  const l = [];
  for (const c of s) { a += c.codePointAt(0); b += c.charCodeAt(0); l.push(c, c.length); }
  show(a, b, l, [...s], [...s].length);
  const [p, q, ...r] = s;
  show(p, q, r);
}
for (let i = 0; i < 3000; i++) { const n = random(1500) - 300; if (String(n) !== '' + n || `${n}`.length !== (n + '').length) show('wrong', n); note(n); }
show(h);
