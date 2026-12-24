// Characters: codes beyond 16 bits, and no character at all.
const code = (c) => String.fromCharCode(c); console.log([65, 0x10041, 0x20042, -65471, 70000, 2 ** 32 + 67, 68.9, NaN, -1].map((c) => code(c).charCodeAt(0)).join(), String.fromCharCode(0x10048, 0x10049));
const vowel = (c) => ['aeiou'.includes(c), 'aeiou'.indexOf(c)].join(':'); console.log(['a', '', 'u', 'x', 'é', 'io', 'λ'].map(vowel).join(' '));
let hits = 0; for (const c of 'a sentence, é λ'.split('').concat('', 'ou')) if ('aeiou'.includes(c)) hits++; console.log(hits);
// Tables answer for what every object inherits.
const d = {}; for (const k of ['x', 'y' + 1, 'z']) d[k] = k.length; const inherited = d.toString, own = d.hasOwnProperty; console.log(typeof inherited, inherited === {}.toString, typeof own, d.x, typeof d.nothing, inherited.call(d));
// Frozen lists.
const said = (f) => { try { return f(); } catch (e) { return e.name + ': ' + e.message; } };
console.log(said(() => Object.freeze([1]).shift()), said(() => Object.freeze(['a']).pop()), said(() => Object.freeze([1, 2, 3, 4, 5]).copyWithin(1, 0)), said(() => Object.freeze([1, 2, 3, 4, 5]).copyWithin(0, 2)), said(() => Object.freeze([]).shift()), said(() => Object.freeze([1, 2]).shift()));
