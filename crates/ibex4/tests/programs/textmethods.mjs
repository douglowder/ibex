// Methods of strings and conversions between text and numbers, with arguments known and unknown while compiling.
let seed = 7;
const random = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n;
const show = (...a) => console.log(a.map((x) => (Object.is(x, -0) ? '-0' : JSON.stringify(x) ?? String(x))).join(' '));
const texts = ['', 'a', 'Z', 'abc', 'Hello, World', 'ÀÉÎõü', 'ß', 'ŉ', 'İstanbul', 'ΑΣ', 'ΣΑΣ.', '😀', 'a😀b', '\ud83d', 'x\ude00', 'ÿ', 'µ', 'ǆ', 'ǅ', '  pad  ', '\t\n x \u00a0', '\u3000y\u3000', '\ufeffz', '\u00a0', ' ', '      ', 'abcdefgh', 'ABCDEFGHIJKLMNOPQRSTUVWXYZ', 'aaaaaaaaaaaaaaaaaaaaab', '`{@[az AZ', '0123456789', 'mixed Case With ÿ inside', 'éa', '\0', 'a\0b'];
const numbers = [0, 1, -1, 2, 3, 7, 8, 9, 15, 16, 20, 100, -2, -3, -100, 0.5, 1.9, -0.5, -1.5, NaN, Infinity, -Infinity, 4294967296, -4294967296, 2147483648, 1e300, -0];
const pick = (l) => l[random(l.length)];
for (const s of texts) {
  show(s.toUpperCase(), s.toLowerCase(), s.toUpperCase() === s, s.trim(), s.trimStart(), s.trimEnd(), s.length);
  for (const i of numbers) {
    show(i, s.codePointAt(i), s.charCodeAt(i), s.at(i), s.charAt(i), s.substr(i), s.substr(i, 2), s.substr(1, i), s.substring(i), s.slice(i), s.slice(-3, i), s.substring(2, i));
  }
}
for (let k = 0; k < 400; k++) {
  const s = pick(texts), t = pick(texts), i = pick(numbers), j = pick(numbers), a = random(4), b = a + random(4);
  const u = pick(texts) + pick(texts) + pick(texts);
  show(k, s.lastIndexOf(t), u.lastIndexOf(t), u.lastIndexOf(s[0] ?? 'q'), u.lastIndexOf('a'), u.lastIndexOf(t, i), u.lastIndexOf('b', a), s.localeCompare(t), u.localeCompare(s), s.startsWith(t), u.startsWith(s), u.startsWith(u.slice(0, a)), u.startsWith(u.slice(0, a) + 'x'), u.endsWith(s), u.endsWith(u.slice(-a)), s.concat(t), s.concat(t, i, a, undefined, null, true), s.concat(), u.substr(i, j), u.substr(a, b), u.substr(-a, b), u.at(a), u.at(-a), u.at(-b), u.codePointAt(a), u.search(/[a-z]/), u.search(/x|\d+/g), u.search(/B/i), u.search(/b/y));
}
// Characters that a loop gives.
for (const s of texts.concat('a😀b\ud83dc\ude00', 'Grüße, мир 🎉')) {
  let n = 0, m = 0;
  const l = [];
  for (const c of s) {
    n += c.codePointAt(0);
    m += c.charCodeAt(0);
    if (c !== 'a') l.push(c.codePointAt(0), c.charCodeAt(c.length - 1), c.codePointAt(1), c.charCodeAt(1), c.length);
  }
  show(n, m, l);
}
const lists = [['ab', '', 'c'], 'xyz', ['', 'q']];
for (const l of lists) {
  const out = [];
  for (const c of l) out.push(c.codePointAt(0), c.charCodeAt(0));
  show(out);
}
// From codes.
for (const n of numbers) show(n, String.fromCharCode(n), String.fromCharCode(n + 97, 98, n), String.fromCharCode(n, n));
show(String.fromCharCode(), String.fromCharCode('65'), String.fromCharCode(undefined, null, true, '97'), String.fromCharCode(0xd83d, 0xde00), String.fromCharCode(...[72, 105]), String.fromCharCode(1, 2, 3, 4, 5, 6, 7, 8, 9, 65600));
let w = '';
for (let i = 0; i < 700; i++) w += String.fromCharCode(90 + i);
show(w, w.length);
// Texts as numbers.
const forms = ['', ' ', '0', '-0', '+0', '12', '-12', '+12', ' 12 ', '12px', '1.5', '-1.5', '.5', '-.5', '5.', '.', '-', '+', '-.', '1e3', '1e', 'e1', '0x1F', '-0x1f', '0X1f', '0b101', '0o17', '0x', '123456789012345', '1234567890123456', '12345678901234567890', '0.1', '0.30000000000000004', '3.14159', '123.456', '1234567890.12345', '99999999999999.9', '999999999999999', '9007199254740993', 'Infinity', '-Infinity', 'infinity', 'NaN', '1_000', '1,000', '00012', '012', '1.2.3', '1..2', '\n42\t', '\u00a042', 'é1', '1é', 'z', 'Zz', '101', '777', '-ff', 'FF', '1e-7', '1.7976931348623157e308', '2e308', '000000000000000000001', '0.000001', '0.00000123', '１'];
for (const f of forms) {
  show(f, Number(f), +f, parseInt(f), parseInt(f, 10), parseInt(f, 16), parseInt(f, 2), parseInt(f, 36), parseInt(f, 0), parseInt(f, 1), parseInt(f, 37), parseInt(f, undefined), parseFloat(f), f * 1, f - 0, Number(f + '1'), parseInt(' ' + f));
}
for (const n of numbers.concat(1e21, 1e20, 123456789.75, 1e-6, 1e-7, 9.9e-7, -1e-7, 5e-324, 255.99, 1e22, -1e21)) {
  show(n, parseInt(n), parseInt(n, 10), parseInt(n, 16), parseInt(n / 3), parseFloat(n), parseFloat(n / 7));
}
show(parseInt(null), parseInt(undefined), parseInt(true), parseInt(), parseFloat(null), parseInt('12', '8'), parseInt('0x1f', 16.9), parseInt([15, 2]), parseInt({ toString: () => '77' }), Number([5]), +{ valueOf: () => 3 });
// Numbers as text.
for (const n of numbers.concat(255, 256, 257, 1000, 12345, 99999, 100000, 999999, 1000000, 1234567, 9999999, 10000000, 99999999, 100000000, 2147483647, -2147483648, -999999, -1000000, -9999999, -10000000, 9007199254740991, 9007199254740992, 0.1, 255.5, -255.255, 1 / 3).filter((n) => Math.abs(n) < 1e18 || !Number.isFinite(n))) {
  show(n, String(n), `${n}`, '' + n, n.toString(), n.toString(2), n.toString(3), n.toString(7), n.toString(8), n.toString(10), n.toString(16), n.toString(32), n.toString(36), n.toString(undefined));
}
let h = 0;
for (let i = -1100; i < 1100; i++) for (const c of String(i * 9973) + String(i) + (i * 31).toString(16) + (i * 7919).toString(36) + (i >>> 0).toString(2)) h = (h * 31 + c.charCodeAt(0)) | 0;
show(h);
for (let i = 0; i < 4000; i++) { const n = (random(2) ? 1 : -1) * random(10 ** (1 + random(9))); if (String(n) !== '' + n || Number(String(n)) !== n || parseInt(String(n)) !== n || parseInt(n.toString(16), 16) !== n) show('wrong', n); }
for (const bad of [1, 37, 0, NaN, 2.5, -3, 36.9]) { try { show(bad, (35.5).toString(bad)); } catch (e) { show(bad, e.name, e.message); } }
const maybe = [undefined, 'Text', undefined, 'x'];
for (const m of maybe) { try { show(m.toUpperCase(), m.at(-1), m.codePointAt(0), m.trim(), m.search(/t/)); } catch (e) { show(e.name, e.message); } }
for (let i = 0; i < 3000; i++) {
  let s = '';
  for (let n = 1 + random(40); n > 0; n--) s += '0123456789abcdefghijklmnopqrstuvwxyz'[random(36)];
  const base = 2 + random(35);
  let d = '';
  for (const c of s) if (parseInt(c, 36) < base) d += c;
  h = (h * 31 + parseInt(d, base).toString().length) | 0;
  show(d, base, parseInt(d, base));
}
show(parseInt('1' + '0'.repeat(400), 2), parseInt('f'.repeat(256), 16), parseInt('f'.repeat(257), 16), parseInt('1'.repeat(1024), 2), parseInt('9'.repeat(400)), parseInt('20000000000001', 16), parseInt('200000000000010000000000000000000001', 16), Number('0x20000000000001'), Number('0x200000000000018'), Number('0b' + '1'.repeat(54)));
