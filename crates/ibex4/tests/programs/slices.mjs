// Parts of strings: every pair of positions, from plain, wide and joined strings, near the end of memory's last word.
const plain = 'abcdefghijklmnopqrstuvwxyz', wide = 'añ日本語テキスト\u{1F600}xyz', latin = 'àéîõü-ÿþ', nul = 'a\0b\0\0c';
let joined = ''; for (let i = 0; i < 8; i++) joined += String.fromCharCode(65 + i) + i;
function all(s) { let h = 0; const n = s.length; for (let i = -n - 1; i <= n + 1; i += 2) for (let j = -n - 1; j <= n + 1; j++) { const a = s.slice(i, j), b = s.substring(i, j); h = (h * 31 + a.length * 7 + b.length + (a.length ? a.charCodeAt(0) + a.charCodeAt(a.length - 1) : 0) + (b === a ? 1 : 0)) % 1000003; } return h; }
console.log(all(plain.slice(0, 12)), all(wide), all(latin), all(nul), all(joined));
function tails(s) { const out = []; for (let i = 0; i < s.length; i++) out.push(s.slice(i)); return out; }
console.log(tails(plain).join(), tails(latin).join(), tails(nul).map((x) => x.length).join(), tails(wide).join('|'));

// What is copied has to be found again: as a key, in a comparison, joined, and as a property name.
const seen = new Map(), names = {};
for (let i = 0; i + 9 < plain.length; i++) for (let n = 0; n < 10; n++) { const w = plain.slice(i, i + n); seen.set(w, (seen.get(w) ?? 0) + 1); names[w] = (names[w] ?? 0) + n; }
console.log(seen.size, seen.get(''), seen.get('a'), seen.get('ab'), seen.get('abcdefgh'), seen.get('abcdefghi'), names.ab, names.hijklmno, names[''], Object.keys(names).length);
function is(s, i, j) { const w = s.slice(i, j); return (w === 'cd') + 2 * (w === 'cdefghij') + 4 * (w === 'cdefghijk') + 8 * ('cde' === w) + 16 * (w === plain.slice(i, j)) + 32 * (w < 'cdf') + 64 * (w === '\0b'); }
console.log(is(plain, 2, 4), is(plain, 2, 10), is(plain, 2, 11), is(plain, 2, 5), is(plain, 2, 6), is(nul, 1, 3), is(nul, 1, 4));
console.log(plain.slice(1, 3) + plain.slice(3, 9) + latin.slice(0, 2) + wide.slice(1, 3) + nul.slice(0, 2).length, (plain.slice(2, 5) + '!').toUpperCase(), [plain.slice(0, 2), plain.slice(0, 8)], plain.slice(4, 7).split(''));

// Positions that aren't small whole numbers.
console.log(plain.slice(1.9, 4.2), plain.slice(NaN, 3), plain.slice(-3), plain.slice(-3, -1), plain.slice(2 ** 31, 5) === '', plain.slice(-(2 ** 40), 2), plain.slice(3, 2 ** 40), plain.substring(5, 2), plain.substring(-1, 3), plain.substring(NaN, 2), plain.slice(5, 2) === '', plain.slice(undefined, 3), plain.slice(20, undefined));

// Many of them, so that the collector runs while they are in use.
let keep = []; for (let r = 0; r < 150; r++) for (let i = 0; i < 17; i++) { const w = plain.slice(i, i + 2 + i % 8); if ((r * 18 + i) % 97 === 0) keep.push(w); } console.log(keep.length, keep.join(''));
