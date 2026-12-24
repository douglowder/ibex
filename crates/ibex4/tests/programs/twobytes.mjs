// Text that needs two bytes for some characters, growing; splitting; ordering; constant alphabets.
let seed = 5;
const random = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;
const show = (...a) => console.log(a.map((x) => (Object.is(x, -0) ? '-0' : JSON.stringify(x) ?? String(x))).join(' '));
let h = 0;
const note = (x) => { for (let i = 0; i < x.length; i++) h = (h * 31 + x.charCodeAt(i)) | 0; h = (h * 31 + x.length) | 0; };
const pieces = ['a', 'é', '→', 'мир', '', 'some plain text, longer than eight', '😀', 'x'.repeat(60), '界'.repeat(70), 'y'.repeat(300), 'ß'];
for (let k = 0; k < 400; k++) {
  let s = pieces[random(11)], t = s, list = [s], old = [];
  const n = random(60), only = random(3);
  for (let i = 0; i < n; i++) {
    const p = only === 0 ? pieces[random(5)] : only === 1 ? String.fromCharCode(200 + random(200)) : pieces[random(11)];
    if (random(9) === 0) old.push(s, list.join(''));
    if (random(4) === 0) { s += i; list.push(String(i)); } else if (random(5) === 0) { s = s + p + (i / 4); list.push(p, String(i / 4)); } else { s += p; list.push(p); }
    if (random(12) === 0) note(s);
    if (random(15) === 0) { const u = s + '!'; const v = s + '→?'; if (u !== list.join('') + '!' || v !== list.join('') + '→?') show('wrong branch', k, i); }
  }
  if (s !== list.join('')) show('wrong', k, s, list.join(''));
  for (let i = 0; i < old.length; i += 2) if (old[i] !== old[i + 1]) show('wrong old', k, i);
  note(s); note(t);
}
let u = '→';
for (let i = 0; i < 3000; i++) u += String.fromCharCode(i % 700 < 400 ? 97 + (i % 26) : 0x4e00 + i);
note(u);
show(h, u.length, u.slice(0, 5), u.slice(-5));
const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
const vowels = 'aeiou', odd = 'a\0bé\xffa';
for (const c of ['a', 'A', '/', '', 'é', '\0', '\xff', 'ae', 'AB', '→', 'z', 'iou', undefined, 'aeiou', 'aeioux']) {
  try { show(c, alphabet.indexOf(c), vowels.includes(c), vowels.indexOf(c), odd.includes(c), odd.indexOf(c), 'undefined'.includes(c), 'ab'.includes(c), 'ab'.indexOf(c)); } catch (e) { show(e.message); }
}
for (const c of 'Hello, World é→\0') show(c, alphabet.indexOf(c), vowels.includes(c), odd.indexOf(c));
const lines = ['a,b,,c', '', ',', ',,', 'abc', 'é,ü', 'я,ы', 'a, b , c', 'x'.repeat(100) + ',' + 'y'.repeat(100), 'one two  three'];
for (const l of lines) {
  show(l.split(','), l.split(', '), l.split(''), l.split(',', 2), l.split('', 2), l.split(), l.split(undefined, 0), l.split(',').length, l.split(/,/), l.split(/(,)/), l.split(/\s*,\s*/), l.split('x').length);
  const [a, b, ...c] = l.split(',');
  show(a, b, c);
}
let total = 0;
for (let i = 0; i < 20000; i++) { const p = (i + ',' + (i * 7) + ',' + (i % 13)).split(','); total += p.length + Number(p[1]) + p[2].length; }
show(total);
const names = ['alpha', 'Alpha', 'ALPHA', 'beta', 'Bravo', 'alph', 'alphab', '', ' alpha', 'al-pha', 'al pha', 'alpha1', 'alpha10', 'alpha2', 'éclair', 'eclair', 'zebra', 'Zebra', 'a\0b', 'ab', '\0', 'commonprefix-a', 'commonprefix-b', 'commonprefix-', 'commonprefixes', 'x_y', 'x-y', 'xY', 'xy'];
for (const a of names) show(names.map((b) => Math.sign(a.localeCompare(b))).join());
show([...names].sort((a, b) => a.localeCompare(b)));
