// Text that grows piece by piece. In loops, compiled code writes the pieces in place, so what matters is everything
// that ends or interrupts that: other readers, exits, exceptions, wide characters, and text that gets too long.
const sum = (s) => { let h = 0; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return s.length + ':' + h; };
const show = (...a) => console.log(...a.map((x) => typeof x === 'string' && x.length > 60 ? sum(x) : x));
const words = ['a', 'bc', 'def', '', 'é', 'Ω', '😀', '0123456789'.repeat(9), 'x'.repeat(300)];

// Every kind of piece, at lengths around each limit.
function kinds(n, start) {
  let s = start;
  for (let i = 0; i < n; i++) s += `<${i}|${i / 4}|${i % 2 ? null : undefined}|${i % 3 === 0}|${'abc'[i % 4]}>` + i + 'end' + i * 0.1;
  return s;
}
for (const n of [0, 1, 2, 3, 5, 9, 40]) show(n, kinds(n, ''), kinds(n, 'start'), kinds(n, 'z'.repeat(47)), kinds(n, 'z'.repeat(49)), kinds(n, 'é'), kinds(n, 'Ω'), kinds(n, 'Ω'.repeat(50)), kinds(n, 'z'.repeat(5000)));
for (let len = 0; len < 140; len += 3) { let s = ''; for (let i = 0; i < len; i++) s += 'q'; let t = s; for (let i = 0; i < 5; i++) t += i; if (s.length !== len || t !== s + '01234') show('wrong', len); }

// One, two and three texts in a loop, and one made of another.
function several(n) {
  let a = '', b = '', c = '#';
  for (let i = 0; i < n; i++) { a += i; b += a.length % 7; c += b[b.length - 1] + a[0]; if (i % 5 === 4) { a += c.slice(-3); b = b + b.length; } }
  return [a, b, c];
}
show(...several(4)); show(...several(50)); show(...several(700));
function nested(n) {
  let out = '';
  for (let i = 0; i < n; i++) { let row = ''; for (let j = 0; j <= i; j++) row += j; out += row + '\n'; }
  return out;
}
show(nested(3)); show(nested(60));
function prefix(n) { let s = 'end'; for (let i = 0; i < n; i++) s = i + ',' + s; return s; }
function both(n) { let s = '|'; for (let i = 0; i < n; i++) s = '<' + s + '>'; return s; }
function doubled(n) { let s = 'ab'; for (let i = 0; i < n; i++) s += s; return s; }
show(prefix(5), prefix(90), both(4), both(200), doubled(3), doubled(12));

// Ways out of the loop.
function first(list, stop) { let s = ''; for (const w of list) { if (w === stop) return s; s += w; } return s + '!'; }
function until(list, stop) { let s = ''; for (const w of list) { if (w === stop) break; if (w.length > 50) continue; s += w + ' '; } return s; }
for (const w of ['def', '', '😀', 'none']) show(first(words, w), until(words, w));
function either(n) {
  let s = '';
  for (let i = 0; i < n; i++) switch (i % 5) { case 0: s += 'zero'; break; case 1: s += i; case 2: s += 'two'; break; case 3: continue; default: s = s + 'd' + s.length; }
  return s;
}
show(either(4), either(23), either(333));
outer: for (let i = 0; i < 3; i++) { let s = ''; for (let j = 0; ; j++) { s += j; if (j === 30 + i) { show(s); continue outer; } if (s.length > 53) break outer; } }

// Exceptions, with the text read by the handler.
function risky(n, at) {
  let s = '', caught = '';
  for (let i = 0; i < n; i++) {
    try { s += 'a' + i; if (i % at === 1) throw new Error(s); s += 'b'; } catch (e) { caught += e.message.length + ','; s += 'c'; } finally { s += '.'; }
  }
  return [s, caught];
}
show(...risky(5, 2)); show(...risky(200, 7));
function given(n) { let s = 'g'; try { for (let i = 0; ; i++) { s += i; if (i === n) null.x; } } catch { return s; } }
show(given(3), given(100));

// Text that someone else keeps while it goes on growing.
function versions(n) { const kept = []; let s = ''; for (let i = 0; i < n; i++) { s += 'w' + i; if (i % 10 === 0) kept.push(s); } return kept.map(sum).join() + '|' + kept[1] + '|' + sum(s); }
show(versions(15), versions(300));
function branches() {
  let s = ''; for (let i = 0; i < 100; i++) s += 'k';
  let t = s, u = s; for (let i = 0; i < 100; i++) { t += 't'; u += 'uu'; } s += 's';
  return [s, t, u, t.slice(98, 103), u.slice(98, 103), s.slice(98)];
}
show(...branches());
function pieces(n) { const out = []; let s = ''; for (let i = 0; i < n; i++) { s += i; if (s.length > 20) { out.push(s); s = ''; } } out.push(s); return out; }
show(pieces(60).join('/'), pieces(3));
function looked(n) { let s = '', t = 0; for (let i = 0; i < n; i++) { s += i % 10; t += s.length + s.charCodeAt(s.length - 1) + (s === '01' ? 1000 : 0) + (s.endsWith('45') ? 1 : 0); } return t; }
show(looked(3), looked(500));
const keys = {}; { let s = ''; for (let i = 0; i < 60; i++) { s += 'k'; keys[s] = i; } show(Object.keys(keys).length, keys.kkk, keys['k'.repeat(60)], new Map([['k'.repeat(60), 1]]).get(s)); }
const made = []; function held(n) { let s = ''; for (let i = 0; i < n; i++) { s += i; made.push({ s, f: () => s.length }); } return s; }
show(held(40)); show(made[3].s, made[39].s, made[0].f());

// Wide characters, at the start and later.
function wide(n, at) { let s = ''; for (let i = 0; i < n; i++) s += i === at ? 'Ω' : i % 7 === 3 ? 'é' : 'n'; return s; }
for (const [n, at] of [[5, 0], [5, 4], [60, 0], [60, 47], [60, 48], [60, 59], [400, 1], [400, 399], [5000, 4100], [70, 99]]) show(wide(n, at), wide(n, at).indexOf('Ω'));
function mixed() { let s = 'é'.repeat(30); for (const w of words) for (const v of words) s += v + w; return s; }
show(mixed(), [...mixed()].length);

// Many parts, long parts and empty parts.
function parts(n) { let s = ''; for (let i = 0; i < n; i++) s += `${i}a${i}b${i}c${i}d${i}e${i}f${i}g${i}h${i}i${i}j${i}k${i}l${i}m${i}n${i}o${i}p${i}q${i}r${i}s${i}t${i}u${i}v${i}w${i}x${i}y${i}z${i}A${i}B${i}C${i}D${i}E${i}F${i}G${i}H${i}`; return s; }
show(parts(1), parts(3), parts(90));
function long(n) { let s = ''; const p = 'long'.repeat(700); for (let i = 0; i < n; i++) { s += p; s += ''; s += i; } return s; }
show(long(1), long(2), long(40));
function nothing(n) { let s = ''; for (let i = 0; i < n; i++) s += ''; return s; }
show(nothing(9) === '', nothing(9).length);

// Escaping one character at a time, as templates do.
const escape = (t) => { let o = ''; for (let i = 0; i < t.length; i++) { const c = t[i]; o += c === '<' ? '&lt;' : c === '&' ? '&amp;' : c === '"' ? '&quot;' : c; } return o; };
show(escape('a<b & "c" é'), escape('<&"x'.repeat(99)), escape('Ω<&"'.repeat(40)));
const row = (i) => `<li class="${i % 2 ? 'odd' : 'even'}">${escape('item <' + i + '>')}</li>`;
{ let s = '<ul>'; for (let i = 0; i < 80; i++) s += row(i); show(s + '</ul>', s.slice(0, 50)); }

// Too long.
try { let s = 'x'.repeat(2 ** 20); for (let i = 0; i < 40; i++) s += s; show(s.length); } catch (e) { console.log(e.name, e.message); }
try { let s = '', p = 'y'.repeat(2 ** 24); for (let i = 0; i < 100; i++) s += p; show(s.length); } catch (e) { console.log(e.name, e.message); }

// Many texts, so that growing ones move and old ones go.
let total = 0;
for (let r = 0; r < 400; r++) { let s = 'r' + r; for (let i = 0; i < r % 90; i++) s += i + '-'; total = (total * 7 + s.length + s.charCodeAt(s.length >> 1)) % 1000003; }
show(total);

// Text that goes on in the room behind an older one, while the older one goes on as well.
function beside(a, n, k) { let t = a, c = ''; for (let i = 0; i < n; i++) { t += 'y'; if (i === k) c = a + 'zz'; } return [t.length, t.slice(-n - 3), c.length, c.slice(-5)]; }
function older(n) { let a = 'x'.repeat(n); for (let i = 0; i < 3; i++) a += 'abc' + i; return a; }
for (const n of [1, 40, 60, 300, 5000]) for (const k of [0, 3, 8]) { const a = older(n); console.log(...beside(a, 9, k), a.slice(-4), a.length, beside(a, 9, k)[1]); }
