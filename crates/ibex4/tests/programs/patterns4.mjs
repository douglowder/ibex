// Random patterns on random texts, matched, searched for, split at and replaced.
const lines = [];
const say = (...a) => lines.push(JSON.stringify(a));
const texts = ["ac k   1s1", "\"\u00df\u00dfc- 1a1aB1 c", "cAb - \u0000\u00e9cacc1ka1bcb1bA.ca1ccb1 A 1 -ca1-_acbc1\u00c9acAcb\u00df1a", "aaaA ccc-\u0000 -aAb-cAbsbA  1--. -abA  -1cA.bA-AaA \"\u00e9b x", "A--- a-c- cbk", "b\"ab-BA\nbbb", " ", "", "Ab\nb-scAkA \u212aa", "--1-  b1A", "_A1", " A\u0000Ab- \nb\u000011b", "-cAc", "b1 bAAb1", "bb\\ A", "bAAk_\u00df A\"b-.", "11cA- 1b-b-\n", "cB- a11b\"1\u212a\n", "1", "a\n-cAbA1", "A\u00e9sb b", "-ca\u0000A ", "Accb\u00df -.", "1b"];
function f0(t, at) {
  const m = /\D{2,}\b/i.exec(t);
  say(0, 'm', m === null ? null : [m.index, m[0]]);
  const re = /\D{2,}\b/iy; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/\D{2,}\b/i.test(t), t.search(/\D{2,}\b/i), t.split(/\D{2,}\b/i), t.replace(/\D{2,}\b/ig, '[$1]'), t.match(/\D{2,}\b/ig));
}
function f1(t, at) {
  const m = /[^\\\w"a]((?:bc1_){0,2}x)(\.AB_\Dk)/i.exec(t);
  say(1, 'm', m === null ? null : [m.index, m[0], m[1], m[2]]);
  const re = /[^\\\w"a]((?:bc1_){0,2}x)(\.AB_\Dk)/ig; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0], m[1], m[2]]); if (m === null || m[0] === '') break; }
  say(/[^\\\w"a]((?:bc1_){0,2}x)(\.AB_\Dk)/i.test(t), t.search(/[^\\\w"a]((?:bc1_){0,2}x)(\.AB_\Dk)/i), t.split(/[^\\\w"a]((?:bc1_){0,2}x)(\.AB_\Dk)/i), t.replace(/[^\\\w"a]((?:bc1_){0,2}x)(\.AB_\Dk)/ig, '[$1]'), t.match(/[^\\\w"a]((?:bc1_){0,2}x)(\.AB_\Dk)/ig));
  const x = /[^\\\w"a]((?:bc1_){0,2}x)(\.AB_\Dk)/id.exec(t); say(x === null ? null : [...x.indices]);
}
function f2(t, at) {
  const m = /"(?:[^"\\]|\\.)*"\D(?!\S|b|[^ßB\n"]A_B_bBa\B)(?!\bc$\B)["]/im.exec(t);
  say(2, 'm', m === null ? null : [m.index, m[0]]);
  const re = /"(?:[^"\\]|\\.)*"\D(?!\S|b|[^ßB\n"]A_B_bBa\B)(?!\bc$\B)["]/imy; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/"(?:[^"\\]|\\.)*"\D(?!\S|b|[^ßB\n"]A_B_bBa\B)(?!\bc$\B)["]/im.test(t), t.search(/"(?:[^"\\]|\\.)*"\D(?!\S|b|[^ßB\n"]A_B_bBa\B)(?!\bc$\B)["]/im), t.split(/"(?:[^"\\]|\\.)*"\D(?!\S|b|[^ßB\n"]A_B_bBa\B)(?!\bc$\B)["]/im), t.replace(/"(?:[^"\\]|\\.)*"\D(?!\S|b|[^ßB\n"]A_B_bBa\B)(?!\bc$\B)["]/img, '[$1]'), t.match(/"(?:[^"\\]|\\.)*"\D(?!\S|b|[^ßB\n"]A_B_bBa\B)(?!\bc$\B)["]/img));
}
function f3(t, at) {
  const m = /((?:(?:aababA){1,}?)b1bc){2,}\n{2,}cBa1_/i.exec(t);
  say(3, 'm', m === null ? null : [m.index, m[0], m[1]]);
  const re = /((?:(?:aababA){1,}?)b1bc){2,}\n{2,}cBa1_/ig; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0], m[1]]); if (m === null || m[0] === '') break; }
  say(/((?:(?:aababA){1,}?)b1bc){2,}\n{2,}cBa1_/i.test(t), t.search(/((?:(?:aababA){1,}?)b1bc){2,}\n{2,}cBa1_/i), t.split(/((?:(?:aababA){1,}?)b1bc){2,}\n{2,}cBa1_/i), t.replace(/((?:(?:aababA){1,}?)b1bc){2,}\n{2,}cBa1_/ig, '[$1]'), t.match(/((?:(?:aababA){1,}?)b1bc){2,}\n{2,}cBa1_/ig));
}
function f4(t, at) {
  const m = /(?!\w)^"/m.exec(t);
  say(4, 'm', m === null ? null : [m.index, m[0]]);
  const re = /(?!\w)^"/my; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/(?!\w)^"/m.test(t), t.search(/(?!\w)^"/m), t.split(/(?!\w)^"/m), t.replace(/(?!\w)^"/mg, '[$1]'), t.match(/(?!\w)^"/mg));
  const x = /(?!\w)^"/md.exec(t); say(x === null ? null : [...x.indices]);
}
function f5(t, at) {
  const m = /(\d+)(?:\.(\d+))?\B\B([_Éék][^1B-bc_])É/m.exec(t);
  say(5, 'm', m === null ? null : [m.index, m[0], m[1], m[2], m[3]]);
  const re = /(\d+)(?:\.(\d+))?\B\B([_Éék][^1B-bc_])É/my; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0], m[1], m[2], m[3]]); if (m === null || m[0] === '') break; }
  say(/(\d+)(?:\.(\d+))?\B\B([_Éék][^1B-bc_])É/m.test(t), t.search(/(\d+)(?:\.(\d+))?\B\B([_Éék][^1B-bc_])É/m), t.split(/(\d+)(?:\.(\d+))?\B\B([_Éék][^1B-bc_])É/m), t.replace(/(\d+)(?:\.(\d+))?\B\B([_Éék][^1B-bc_])É/mg, '[$1]'), t.match(/(\d+)(?:\.(\d+))?\B\B([_Éék][^1B-bc_])É/mg));
}
function f6(t, at) {
  const m = /$(?!)/imu.exec(t);
  say(6, 'm', m === null ? null : [m.index, m[0]]);
  const re = /$(?!)/imuy; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('y', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/$(?!)/imu.test(t), t.search(/$(?!)/imu), t.split(/$(?!)/imu), t.replace(/$(?!)/imug, '[$1]'), t.match(/$(?!)/imug));
  const x = /$(?!)/imud.exec(t); say(x === null ? null : [...x.indices]);
}
function f7(t, at) {
  const m = /(?:)/.exec(t);
  say(7, 'm', m === null ? null : [m.index, m[0]]);
  const re = /(?:)/g; re.lastIndex = at;
  for (let k = 0; k < 4; k++) { const m = re.exec(t); say('g', re.lastIndex, m === null ? null : [m.index, m[0]]); if (m === null || m[0] === '') break; }
  say(/(?:)/.test(t), t.search(/(?:)/), t.split(/(?:)/), t.replace(/(?:)/g, '[$1]'), t.match(/(?:)/g));
}
for (const t of texts) { const at = t.length >> 2; f0(t, at); f1(t, at); f2(t, at); f3(t, at); f4(t, at); f5(t, at); f6(t, at); f7(t, at); }
console.log(lines.join('\n'));
