// Named groups of a match, read in every way.
const DATE = /^(?<year>\d{4})-(?<month>\d\d)(?:-(?<day>\d\d))?$/, KV = /(?<key>\w+)=(?<value>"[^"]*"|\w*)/;
const dates = ['2026-12-22', '1999-01', 'nope', '0001-02-03', ''];
for (const s of dates) {
  const m = DATE.exec(s);
  if (!m) { console.log('no', s); continue; }
  const { year, month, day = '--' } = m.groups;
  console.log(year, month, day, m.index, m.groups.day, m.groups.year.length, m[1] === year);
}
console.log(dates.map((s) => s.match(DATE)?.groups?.month ?? 'none').join());
console.log(dates.map((s) => { const g = DATE.exec(s)?.groups; return g ? g.year + g.month : '-'; }).join());
const all = (s) => { const g = KV.exec(s)?.groups; if (g === undefined) return null; return { [g.key]: g.value }; };
console.log(all('a=1'), all('x="y z"'), all('q='), all('?'));
// The whole object is needed after all
const whole = KV.exec('k=v').groups; console.log(whole, Object.keys(whole).join(), JSON.stringify(whole));
const { key, ...rest } = KV.exec('k2=v2').groups; console.log(key, rest);
const pick = (s, name) => KV.exec(s)?.groups[name]; console.log(pick('z=1', 'key'), pick('z=1', 'value'), pick('', 'key'));
// Either of two patterns, with the names in other places, or in the same
const flip = (b) => (b ? /(?<a>\d)(?<b>\w)/ : /(?<b>\w)(?<a>\d)/);
for (const b of [true, false]) { const m = flip(b).exec('x1y2'); console.log(m.groups.a, m.groups.b, m[0], m[1]); }
const same = (b) => (b ? /(?<a>\d)-(?<b>\w)/ : /(?<a>\d):(?<b>\w)/);
for (const s of ['1-x', '2:y', '3']) for (const b of [true, false]) { const g = same(b).exec(s)?.groups; console.log(s, b, g?.a, g && g.b); }
const mixed = (b) => (b ? /(?<a>\d)/ : /(\d)/);
for (const b of [true, false]) { const m = mixed(b).exec('7'); console.log(m.groups?.a, m.groups === undefined, m[1]); }
// One name in several places
const either = /(?<n>a)\d|(?<n>b)\w/; for (const s of ['a1', 'bz', 'c']) { try { console.log(either.exec(s)?.groups.n); } catch (e) { console.log(e.name); } }
// Without names, or with one that isn't there
console.log(/(\d)/.exec('1').groups, 'x1'.match(/(?<d>\d)/).groups.e);
try { console.log(/(\d)/.exec('1').groups.d); } catch (e) { console.log(e.message); }
try { console.log(/(?<d>\d)/.exec('x').groups.d); } catch (e) { console.log(e.message); }
// Kept, changed and collected
const kept = []; const LINE = /(?<w>\w+) (?<n>\d+)/;
for (let i = 0; i < 3000; i++) { const g = LINE.exec(`word${i} ${i * 7}`).groups; if (i % 500 === 0) kept.push(g); else if (g.n % 1000 === 0) kept.push({ w: g.w, n: g.n }); }
console.log(kept.map((g) => g.w + g.n).join());
let last = null; for (let i = 0; i < 3000; i++) { const m = LINE.exec(`w${i} ${i}`); if (i % 7 === 0) last = m; } console.log(last.groups.w, last.groups.n, last.index);
const m = LINE.exec('changed 1'); m.groups.w = 'other'; console.log(m.groups.w, m[1]);
let text = 'x=1 y=2 z=3'; const G = /(?<k>\w)=(?<v>\d)/g; let f; const got = []; while ((f = G.exec(text)) !== null) { const { k, v } = f.groups; got.push(k + v + f.index); } console.log(got.join());
for (const { groups: { k, v } } of text.matchAll(G)) console.log(k, v);
const nested = (s) => { const m = DATE.exec(s); return m && (() => m.groups.year)(); }; console.log(nested('2020-01'), nested('x'));
