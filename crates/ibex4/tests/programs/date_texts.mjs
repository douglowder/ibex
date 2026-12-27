// Random texts that look like dates.
let s = 98765; const rnd = (n) => { s = Math.imul(s, 1103515245) + 12345 | 0; return Math.floor((s >>> 1) / 2147483648 * n) };
const pick = (a) => a[rnd(a.length)];
const two = (n) => String(n).padStart(2, '0');
const months = ['Jan', 'february', 'MAR', 'Apr.', 'may', 'June', 'Julyish', 'aug', 'Sept', 'oct', 'November', 'Dec'], zones = ['Z', 'z', 'GMT', 'utc', 'UT', 'EST', 'edt', 'PST', 'PDT', 'cst', 'MDT', 'ESTX', 'CET', 'T', 't'];
const seps = [' ', ' ', '-', '/', '.', ':', ',', ', ', '', '  ', '\t', '--', '::', '+', '(', ')', '\u00a0', '_', '#', "'"];
const number = () => pick([() => String(rnd(32)), () => two(rnd(32)), () => String(1900 + rnd(200)), () => two(rnd(62)), () => String(rnd(100000)), () => '0'.repeat(rnd(4)) + rnd(500), () => String(rnd(12) + 1), () => String(rnd(1e9)) + rnd(1e6)])();
const time = () => pick([() => `${rnd(25)}:${two(rnd(61))}`, () => `${two(rnd(25))}:${two(rnd(60))}:${two(rnd(61))}`, () => `${two(rnd(24))}:${two(rnd(60))}:${two(rnd(60))}.${rnd(10000)}`, () => `${rnd(13)}:${two(rnd(60))} ${pick(['am', 'PM', 'a.m.', 'pmx'])}`, () => `${rnd(24)}:`, () => `${rnd(24)}::${rnd(60)}`])();
const zone = () => pick([() => pick(zones), () => `${pick(['+', '-'])}${two(rnd(24))}:${two(rnd(60))}`, () => `GMT${pick(['+', '-'])}${rnd(15)}`, () => `${pick(['+', '-'])}${two(rnd(24))}${two(rnd(60))}`, () => `UTC ${pick(['+', '-'])} ${rnd(20000)}`, () => pick(['+', '-']) + number(), () => pick(['+', '-']) + rnd(14) + ':' + rnd(70)])();
const iso = () => `${pick(['', '', '', '+00', '-00', '+01', '-10'])}${two(rnd(100))}${two(rnd(100))}${pick(['', `-${two(rnd(14))}`, `-${two(rnd(13))}-${two(rnd(33))}`, `-${two(rnd(13))}-${two(rnd(33))}`, `-${rnd(13)}-${rnd(33)}`])}${pick(['', '', 'T' + two(rnd(26)) + ':' + two(rnd(61)), 'T' + two(rnd(25)) + ':' + two(rnd(61)) + ':' + two(rnd(61)), 'T' + two(rnd(24)) + ':' + two(rnd(60)) + ':' + two(rnd(60)) + '.' + pick([rnd(10), two(rnd(100)), rnd(1000), '000' + rnd(100000), rnd(1e9) + '' + rnd(1e5)]), 't24:00', 'T24:00:00.000', ' ' + time()])}${pick(['', 'Z', 'z', '+01:00', '-0330', '+2', ' Z', zone()])}`;
const date = () => pick([() => `${pick(months)} ${rnd(33)} ${1900 + rnd(200)}`, () => `${rnd(33)} ${pick(months)} ${rnd(120)}`, () => `${rnd(14)}/${rnd(33)}/${1900 + rnd(200)}`, () => `${rnd(14)}-${rnd(33)}-${rnd(100)}`, () => `${1900 + rnd(200)}/${rnd(14)}/${rnd(33)}`, () => `${pick(['Mon', 'Tuesday', 'x'])}, ${two(rnd(33))} ${pick(months)} ${1900 + rnd(200)}`, () => `${pick(months)}-${rnd(33)}-${rnd(3000)}`, () => `${rnd(33)}-${pick(months)}-${rnd(3000)}`])();
const any = () => { let t = ''; for (let i = 0, n = 1 + rnd(7); i < n; i++) t += pick([number, number, () => pick(months), () => pick(zones), time, zone, () => pick(['(', ')', '(x)', '((a) b)', 'at', 'of', '.', 'é', '\u202f'])])() + pick(seps); return t };
const text = () => pick([iso, iso, any, () => date(), () => date() + pick([' ', ', ', ' at ', 'T', '']) + time(), () => date() + ' ' + time() + pick([' ', '']) + zone(), () => time() + ' ' + date(), () => `${date()} (${date()}) ${time()}`, () => date() + pick(seps) + any()])();
let valid = 0; const lines = [];
for (let i = 0; i < 4000; i++) { const x = text(), t = Date.parse(x); if (t === t) valid++; lines.push(JSON.stringify(x) + ' ' + t) }
console.log(lines.join('\n')); console.log(valid);
{
// Random times and dates in the zone of the environment.
let s = 12345; const rnd = () => (s = Math.imul(s, 1103515245) + 12345 | 0, (s >>> 1) / 2147483648);
let h = 0; const lines = [];
for (let i = 0; i < 3000; i++) {
  const r = i % 6, span = r === 0 ? 8.64e15 : r === 1 ? 1e13 : r === 2 ? 4e12 : 2.2e12;
  const t = Math.floor((rnd() * 2 - (r > 2 ? 0 : 1)) * span / (r === 5 ? 1.8e6 : 1)) * (r === 5 ? 1.8e6 : 1), d = new Date(t);
  const parts = [d.getFullYear(), d.getMonth(), d.getDate(), d.getHours(), d.getMinutes(), d.getSeconds(), d.getMilliseconds(), d.getDay(), d.getTimezoneOffset()];
  const back = new Date(parts[0], parts[1], parts[2], parts[3], parts[4], parts[5], parts[6]).getTime(), text = i % 20 === 0 ? d.toString() : d.toISOString(), u = d.toUTCString();
  const line = t + ' ' + parts.join() + ' ' + back + ' ' + text + ' ' + u + ' ' + Date.parse(d.toDateString() + ' 01:30') + ' ' + new Date(parts[0], parts[1], parts[2], 2, 30).getTime();
  lines.push(line);
}
console.log(lines.join('\n'));
}
