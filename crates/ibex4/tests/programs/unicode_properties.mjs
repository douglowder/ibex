// Unicode properties in patterns: which characters have them, for every character there is.
const all = [
  ["L", /\p{L}+/gu], ["LC", /\p{LC}+/gu], ["Lu", /\p{Lu}+/gu], ["Ll", /\p{Ll}+/gu], ["Lt", /\p{Lt}+/gu], ["Lm", /\p{Lm}+/gu], ["Lo", /\p{Lo}+/gu],
  ["M", /\p{M}+/gu], ["Mn", /\p{Mn}+/gu], ["Mc", /\p{Mc}+/gu], ["Me", /\p{Me}+/gu], ["N", /\p{N}+/gu], ["Nd", /\p{Nd}+/gu], ["Nl", /\p{Nl}+/gu], ["No", /\p{No}+/gu],
  ["P", /\p{P}+/gu], ["Pc", /\p{Pc}+/gu], ["Pd", /\p{Pd}+/gu], ["Ps", /\p{Ps}+/gu], ["Pe", /\p{Pe}+/gu], ["Pi", /\p{Pi}+/gu], ["Pf", /\p{Pf}+/gu], ["Po", /\p{Po}+/gu],
  ["S", /\p{S}+/gu], ["Sm", /\p{Sm}+/gu], ["Sc", /\p{Sc}+/gu], ["Sk", /\p{Sk}+/gu], ["So", /\p{So}+/gu], ["Z", /\p{Z}+/gu], ["Zs", /\p{Zs}+/gu], ["Zl", /\p{Zl}+/gu], ["Zp", /\p{Zp}+/gu],
  ["C", /\p{C}+/gu], ["Cc", /\p{Cc}+/gu], ["Cf", /\p{Cf}+/gu], ["Cs", /\p{Cs}+/gu], ["Co", /\p{Co}+/gu], ["Cn", /\p{Cn}+/gu],
  ["Any", /\p{Any}+/gu], ["ASCII", /\p{ASCII}+/gu], ["AHex", /\p{AHex}+/gu], ["Alpha", /\p{Alphabetic}+/gu], ["Lower", /\p{Lowercase}+/gu], ["Upper", /\p{Uppercase}+/gu], ["space", /\p{White_Space}+/gu],
  ["Assigned", /\p{Assigned}+/gu], ["IDS", /\p{ID_Start}+/gu], ["IDC", /\p{ID_Continue}+/gu], ["Emoji", /\p{Emoji}+/gu], ["EPres", /\p{Emoji_Presentation}+/gu],
  ["EMod", /\p{Emoji_Modifier}+/gu], ["EBase", /\p{Emoji_Modifier_Base}+/gu], ["EComp", /\p{Emoji_Component}+/gu], ["not L", /\P{L}+/gu], ["not Cs", /\P{Cs}+/gu], ["not IDC", /[^\p{IDC}]+/gu],
];
// The surrogates come in reverse, so that no two of them make a pair.
const parts = [];
for (let from = 0; from < 0x110000; from += 0x1000) {
  const units = [];
  for (let c = from; c < from + 0x1000; c++) c < 0x10000 ? units.push(c) : units.push(0xd800 + ((c - 0x10000) >> 10), 0xdc00 + (c & 1023));
  parts.push(String.fromCharCode(...(from === 0xd000 ? units.reverse() : units)));
}
for (const [name, re] of all) {
  let n = 0, h = 2166136261;
  for (const s of parts) {
    if (!re.test(s)) continue;
    re.lastIndex = 0;
    for (const m of s.matchAll(re)) (n++, h = Math.imul(h ^ m.index, 16777619), h = Math.imul(h ^ m[0].length, 16777619));
  }
  console.log(name, n, h >>> 0);
}
