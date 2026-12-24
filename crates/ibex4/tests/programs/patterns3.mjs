// Random patterns on random texts, matched, searched for, split at and replaced.
const lines = [];
const say = (...a) => lines.push(JSON.stringify(a));
const texts = ["k-1-\"ca_ \ns\u00dfa-x1A\u00dfa  \u00001aaAbAAaxabaA1c", "acxb1AAaAcA1ka\u0000--bcc- \\1-\"c\" -A x1_sA\\-s1b", "b1\u00c9a1a 1-b a.- \n \u00dfb1b\n.abbbacAaac\u00df ", "B \u00e9c 1bbac\\bb\u00dfA  bb1c-\u00c91-c\nsb A1caabacB-bA1-a1bA A", "a-aAcA1-cbA", ".Ak", "A\u0000aA ab1- \"", "A", " _A  bkba\u00e9 \u212aa", " a1bbA", "-b- cbc  cc ", "a1a-Absa", "b1 c1_aaAk_", "x-", "s bccs --", " c", "\u00dfA1-c\"11c-_ac", "1_-_ ac\u212a\u0000", "abaaAcA -b", "_\u00dfkk-abc", "a1b1.bAa", "aaaa-abA A1", " Aabb xa.", "c \"1b"];
function f0(t, at) {
  const m = /\\|($)|(?<=a)(?<=ABA_\bAé)|(?<=ab)/iu.exec(t);
  say(0, 'm', m === null ? null : [m.index, m[0], m[1]]);
  const re = /\\|($)|(?<=a)(?<=ABA_\bAé)|(?<=ab)/iug; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0], m[1]]); if (m === null || m[0] === '') break; }
  say(/\\|($)|(?<=a)(?<=ABA_\bAé)|(?<=ab)/iu.test(t), t.search(/\\|($)|(?<=a)(?<=ABA_\bAé)|(?<=ab)/iu), t.split(/\\|($)|(?<=a)(?<=ABA_\bAé)|(?<=ab)/iu), t.replace(/\\|($)|(?<=a)(?<=ABA_\bAé)|(?<=ab)/iug, '[$1]'), t.match(/\\|($)|(?<=a)(?<=ABA_\bAé)|(?<=ab)/iug));
}
function f1(t, at) {
  const m = /(?!$[]||$\bA{6}?|a[^ß]abcBB1)(?<=a)/s.exec(t);
  say(1, 'm', m === null ? null : [m.index, m[0]]);
  const re = /(?!$[]||$\bA{6}?|a[^ß]abcBB1)(?<=a)/sg; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/(?!$[]||$\bA{6}?|a[^ß]abcBB1)(?<=a)/s.test(t), t.search(/(?!$[]||$\bA{6}?|a[^ß]abcBB1)(?<=a)/s), t.split(/(?!$[]||$\bA{6}?|a[^ß]abcBB1)(?<=a)/s), t.replace(/(?!$[]||$\bA{6}?|a[^ß]abcBB1)(?<=a)/sg, '[$1]'), t.match(/(?!$[]||$\bA{6}?|a[^ß]abcBB1)(?<=a)/sg));
  const x = /(?!$[]||$\bA{6}?|a[^ß]abcBB1)(?<=a)/sd.exec(t); say(x === null ? null : [...x.indices]);
}
function f2(t, at) {
  const m = /c{5,}?sß{1,}(?:(?<n>_cb1aB(?<!\w1)\\*?)|[]{6}É|((?![B11\-]{6}A{1,}c))\n{2,})+/i.exec(t);
  say(2, 'm', m === null ? null : [m.index, m[0], m[1], m[2]]);
  const re = /c{5,}?sß{1,}(?:(?<n>_cb1aB(?<!\w1)\\*?)|[]{6}É|((?![B11\-]{6}A{1,}c))\n{2,})+/ig; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0], m[1], m[2]]); if (m === null || m[0] === '') break; }
  say(/c{5,}?sß{1,}(?:(?<n>_cb1aB(?<!\w1)\\*?)|[]{6}É|((?![B11\-]{6}A{1,}c))\n{2,})+/i.test(t), t.search(/c{5,}?sß{1,}(?:(?<n>_cb1aB(?<!\w1)\\*?)|[]{6}É|((?![B11\-]{6}A{1,}c))\n{2,})+/i), t.split(/c{5,}?sß{1,}(?:(?<n>_cb1aB(?<!\w1)\\*?)|[]{6}É|((?![B11\-]{6}A{1,}c))\n{2,})+/i), t.replace(/c{5,}?sß{1,}(?:(?<n>_cb1aB(?<!\w1)\\*?)|[]{6}É|((?![B11\-]{6}A{1,}c))\n{2,})+/ig, '[$1]'), t.match(/c{5,}?sß{1,}(?:(?<n>_cb1aB(?<!\w1)\\*?)|[]{6}É|((?![B11\-]{6}A{1,}c))\n{2,})+/ig));
  const x = /c{5,}?sß{1,}(?:(?<n>_cb1aB(?<!\w1)\\*?)|[]{6}É|((?![B11\-]{6}A{1,}c))\n{2,})+/id.exec(t); say(x === null ? null : [...x.indices]);
}
function f3(t, at) {
  const m = /\bA{5,7}(?<=a)(?:(?!\b))/.exec(t);
  say(3, 'm', m === null ? null : [m.index, m[0]]);
  const re = /\bA{5,7}(?<=a)(?:(?!\b))/g; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/\bA{5,7}(?<=a)(?:(?!\b))/.test(t), t.search(/\bA{5,7}(?<=a)(?:(?!\b))/), t.split(/\bA{5,7}(?<=a)(?:(?!\b))/), t.replace(/\bA{5,7}(?<=a)(?:(?!\b))/g, '[$1]'), t.match(/\bA{5,7}(?<=a)(?:(?!\b))/g));
  const x = /\bA{5,7}(?<=a)(?:(?!\b))/d.exec(t); say(x === null ? null : [...x.indices]);
}
function f4(t, at) {
  const m = /AbB1AA/.exec(t);
  say(4, 'm', m === null ? null : [m.index, m[0]]);
  const re = /AbB1AA/y; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/AbB1AA/.test(t), t.search(/AbB1AA/), t.split(/AbB1AA/), t.replace(/AbB1AA/g, '[$1]'), t.match(/AbB1AA/g));
}
function f5(t, at) {
  const m = /(?<n>("(?=\n[\W"s]cAaba\.|)))/.exec(t);
  say(5, 'm', m === null ? null : [m.index, m[0], m[1], m[2]]);
  const re = /(?<n>("(?=\n[\W"s]cAaba\.|)))/y; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0], m[1], m[2]]); if (m === null || m[0] === '') break; }
  say(/(?<n>("(?=\n[\W"s]cAaba\.|)))/.test(t), t.search(/(?<n>("(?=\n[\W"s]cAaba\.|)))/), t.split(/(?<n>("(?=\n[\W"s]cAaba\.|)))/), t.replace(/(?<n>("(?=\n[\W"s]cAaba\.|)))/g, '[$1]'), t.match(/(?<n>("(?=\n[\W"s]cAaba\.|)))/g));
}
function f6(t, at) {
  const m = /[\0\n_]{2}?(?=(?=[aß_]\w?|(?:_aA_B){2,}\0{2,}?[^]-{1,3})(^){2}?a{5,7}?)||/.exec(t);
  say(6, 'm', m === null ? null : [m.index, m[0], m[1]]);
  const re = /[\0\n_]{2}?(?=(?=[aß_]\w?|(?:_aA_B){2,}\0{2,}?[^]-{1,3})(^){2}?a{5,7}?)||/g; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0], m[1]]); if (m === null || m[0] === '') break; }
  say(/[\0\n_]{2}?(?=(?=[aß_]\w?|(?:_aA_B){2,}\0{2,}?[^]-{1,3})(^){2}?a{5,7}?)||/.test(t), t.search(/[\0\n_]{2}?(?=(?=[aß_]\w?|(?:_aA_B){2,}\0{2,}?[^]-{1,3})(^){2}?a{5,7}?)||/), t.split(/[\0\n_]{2}?(?=(?=[aß_]\w?|(?:_aA_B){2,}\0{2,}?[^]-{1,3})(^){2}?a{5,7}?)||/), t.replace(/[\0\n_]{2}?(?=(?=[aß_]\w?|(?:_aA_B){2,}\0{2,}?[^]-{1,3})(^){2}?a{5,7}?)||/g, '[$1]'), t.match(/[\0\n_]{2}?(?=(?=[aß_]\w?|(?:_aA_B){2,}\0{2,}?[^]-{1,3})(^){2}?a{5,7}?)||/g));
}
function f7(t, at) {
  const m = /k(?<!)(?:\s\b)/mu.exec(t);
  say(7, 'm', m === null ? null : [m.index, m[0]]);
  const re = /k(?<!)(?:\s\b)/mug; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/k(?<!)(?:\s\b)/mu.test(t), t.search(/k(?<!)(?:\s\b)/mu), t.split(/k(?<!)(?:\s\b)/mu), t.replace(/k(?<!)(?:\s\b)/mug, '[$1]'), t.match(/k(?<!)(?:\s\b)/mug));
}
for (const t of texts) { const at = t.length >> 2; f0(t, at); f1(t, at); f2(t, at); f3(t, at); f4(t, at); f5(t, at); f6(t, at); f7(t, at); }
console.log(lines.join('\n'));
