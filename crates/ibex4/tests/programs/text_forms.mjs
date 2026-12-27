// `normalize`, `String.fromCodePoint`, and names taken from `Math` and `JSON`.
// Normalize.
{
  const slug = (s) => s.normalize("NFKD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, "-"); console.log(slug("Crème Brûlée à la carte ½"), "é".normalize("NFD").length, "e\u0301".normalize().length, "ab".normalize("NFC"), "ﬁ".normalize("NFKC"));
  try { "a".normalize("x"); } catch (e) { console.log(e.name, e.message); }
}
// Normalize long.
{
  const l = "ÅéＡ㍿".repeat(1000); for (const f of ["NFC", "NFD", "NFKC", "NFKD"]) { const x = l.normalize(f); let h = 0; for (let i = 0; i < x.length; i++) h = (h * 31 + x.charCodeAt(i)) | 0; console.log(x.length, h); }
}
// From code point.
{
  console.log(String.fromCodePoint(65, 128512, 0x10FFFF).length, String.fromCodePoint(128512), String.fromCodePoint(), String.fromCodePoint("66"), String.fromCodePoint(0xD83D) + String.fromCodePoint(0xDE00));
  for (const x of [-1, 1.5, 0x110000, NaN, "x"]) try { String.fromCodePoint(x); } catch (e) { console.log(e.name, e.message); }
}
// From code point values.
{
  console.log([97, 98].map((c) => String.fromCodePoint(c)).join(""), [..."añ😀"].map((c) => c.codePointAt(0)).map((c) => String.fromCodePoint(c + 1)).join(""), String.fromCodePoint(...[104, 105]));
}
// Math names.
{
  const { floor, max, PI: pi, min: least = 3 } = Math; console.log(floor(2.5), max(1, 2), pi, least(4, 3)); const { parse, stringify } = JSON; console.log(stringify(parse("[1]")));
}
// Math names in functions.
{
  function area(r) { const { PI, round } = Math; return round(PI * r * r); } console.log([1, 2, 3].map(area)); let { sqrt } = Math; sqrt = (x) => -x; console.log(sqrt(4));
}
