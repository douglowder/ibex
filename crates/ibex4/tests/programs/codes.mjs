// Codes of characters beyond 16 bits, of which only the lower ones count.
const code = (c) => String.fromCharCode(c), list = [65, 0x10041, 0x20042, -65471, 70000, 2 ** 32 + 67, 68.9, NaN, -1, 0x10000], names = new Map([['A', 1], ['B', 2], ['C', 3], ['\0', 4]]);
console.log(list.map((c) => code(c).charCodeAt(0)).join(), String.fromCharCode(0x10048, 0x10049), list.map((c) => code(c) === 'A').join(), list.map((c) => names.get(code(c)) ?? 0).join(), list.map((c) => 'ABC'.indexOf(code(c))).join(), new Set(list.map(code)).size);
// Tables answer for what every object inherits.
const d = {}; for (let i = 0; i < 12; i++) d['k' + i * 7] = i; const inherited = d.toString, own = d.hasOwnProperty; console.log(typeof inherited, inherited === {}.toString, typeof own, d.k7, typeof d.nothing, typeof d.valueOf, d.toString());
for (const k of ['toString', 'k14', 'none']) { d[k + '2'] = k; console.log(typeof d.toString, d[k] === undefined, k in d); } d['to' + 'String'] = 5; console.log(d.toString, typeof d.toString);
