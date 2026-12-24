// Random patterns on random texts, matched, searched for, split at and replaced.
const lines = [];
const say = (...a) => lines.push(JSON.stringify(a));
const texts = ["a A1Bcx\u00c9 \u0000--bb", " 11ac\u00df\u00e9Ac-A-A1bA_bkbab-A--  -1-A", "a\u00df.Ab-1Ak1c\u0000a\"Bcbb-x.a-cAB ", "aAcsa aa-baB1b1\\ cA\nxs", "", " b Bb\u00dfb", "", "ca", "-\u212ax", "cAbx \\\u0000cb1a_-", " bkbAa\u00c9- a1", "c-aca--a\\", "c-xA1_\n-Ax\u00e9a ", " ", "\u00dfb a", "bkAb11Aab", "b\"a\u00e9 a-\\c ca", "\u212aa", "c", "kAca-ccca", "\\\"ca_", "-bcb\ncax", "b-aA\"  1", "cc\"A- 1"];
function f0(t, at) {
  const m = /(?:(a)|(b)|c)*/.exec(t);
  say(0, 'm', m === null ? null : [m.index, m[0], m[1], m[2]]);
  const re = /(?:(a)|(b)|c)*/y; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0], m[1], m[2]]); if (m === null || m[0] === '') break; }
  say(/(?:(a)|(b)|c)*/.test(t), t.search(/(?:(a)|(b)|c)*/), t.split(/(?:(a)|(b)|c)*/), t.replace(/(?:(a)|(b)|c)*/g, '[$1]'), t.match(/(?:(a)|(b)|c)*/g));
  const x = /(?:(a)|(b)|c)*/d.exec(t); say(x === null ? null : [...x.indices]);
}
function f1(t, at) {
  const m = /_{6}?(?:\S{6}c*[\b]{6})/is.exec(t);
  say(1, 'm', m === null ? null : [m.index, m[0]]);
  const re = /_{6}?(?:\S{6}c*[\b]{6})/isy; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/_{6}?(?:\S{6}c*[\b]{6})/is.test(t), t.search(/_{6}?(?:\S{6}c*[\b]{6})/is), t.split(/_{6}?(?:\S{6}c*[\b]{6})/is), t.replace(/_{6}?(?:\S{6}c*[\b]{6})/isg, '[$1]'), t.match(/_{6}?(?:\S{6}c*[\b]{6})/isg));
}
function f2(t, at) {
  const m = /((?<n>^c_?|éé+")b{5,7}?)[^ \-]\D/m.exec(t);
  say(2, 'm', m === null ? null : [m.index, m[0], m[1], m[2]]);
  const re = /((?<n>^c_?|éé+")b{5,7}?)[^ \-]\D/mg; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0], m[1], m[2]]); if (m === null || m[0] === '') break; }
  say(/((?<n>^c_?|éé+")b{5,7}?)[^ \-]\D/m.test(t), t.search(/((?<n>^c_?|éé+")b{5,7}?)[^ \-]\D/m), t.split(/((?<n>^c_?|éé+")b{5,7}?)[^ \-]\D/m), t.replace(/((?<n>^c_?|éé+")b{5,7}?)[^ \-]\D/mg, '[$1]'), t.match(/((?<n>^c_?|éé+")b{5,7}?)[^ \-]\D/mg));
}
function f3(t, at) {
  const m = /(?:)/iu.exec(t);
  say(3, 'm', m === null ? null : [m.index, m[0]]);
  const re = /(?:)/iuy; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/(?:)/iu.test(t), t.search(/(?:)/iu), t.split(/(?:)/iu), t.replace(/(?:)/iug, '[$1]'), t.match(/(?:)/iug));
}
function f4(t, at) {
  const m = /(?<=[xa][^xa-zA-Z]+?\n)(?<!ab)/.exec(t);
  say(4, 'm', m === null ? null : [m.index, m[0]]);
  const re = /(?<=[xa][^xa-zA-Z]+?\n)(?<!ab)/g; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/(?<=[xa][^xa-zA-Z]+?\n)(?<!ab)/.test(t), t.search(/(?<=[xa][^xa-zA-Z]+?\n)(?<!ab)/), t.split(/(?<=[xa][^xa-zA-Z]+?\n)(?<!ab)/), t.replace(/(?<=[xa][^xa-zA-Z]+?\n)(?<!ab)/g, '[$1]'), t.match(/(?<=[xa][^xa-zA-Z]+?\n)(?<!ab)/g));
}
function f5(t, at) {
  const m = /(?=k+|bé[^\-é\n])\n|s(kaA??)/.exec(t);
  say(5, 'm', m === null ? null : [m.index, m[0], m[1]]);
  const re = /(?=k+|bé[^\-é\n])\n|s(kaA??)/g; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0], m[1]]); if (m === null || m[0] === '') break; }
  say(/(?=k+|bé[^\-é\n])\n|s(kaA??)/.test(t), t.search(/(?=k+|bé[^\-é\n])\n|s(kaA??)/), t.split(/(?=k+|bé[^\-é\n])\n|s(kaA??)/), t.replace(/(?=k+|bé[^\-é\n])\n|s(kaA??)/g, '[$1]'), t.match(/(?=k+|bé[^\-é\n])\n|s(kaA??)/g));
}
function f6(t, at) {
  const m = /\\/i.exec(t);
  say(6, 'm', m === null ? null : [m.index, m[0]]);
  const re = /\\/iy; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/\\/i.test(t), t.search(/\\/i), t.split(/\\/i), t.replace(/\\/ig, '[$1]'), t.match(/\\/ig));
}
function f7(t, at) {
  const m = /(?<n>\.+\S)\0{2,}?(?<=a)c/m.exec(t);
  say(7, 'm', m === null ? null : [m.index, m[0], m[1]]);
  const re = /(?<n>\.+\S)\0{2,}?(?<=a)c/mg; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0], m[1]]); if (m === null || m[0] === '') break; }
  say(/(?<n>\.+\S)\0{2,}?(?<=a)c/m.test(t), t.search(/(?<n>\.+\S)\0{2,}?(?<=a)c/m), t.split(/(?<n>\.+\S)\0{2,}?(?<=a)c/m), t.replace(/(?<n>\.+\S)\0{2,}?(?<=a)c/mg, '[$1]'), t.match(/(?<n>\.+\S)\0{2,}?(?<=a)c/mg));
}
for (const t of texts) { const at = t.length >> 2; f0(t, at); f1(t, at); f2(t, at); f3(t, at); f4(t, at); f5(t, at); f6(t, at); f7(t, at); }
console.log(lines.join('\n'));
