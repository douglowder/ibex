// Comparing texts in a language and with options.
// Compare in English.
{
console.log(["b", "a", "C", "c", "ä", "B", "_x", "10", "9"].sort((a, b) => a.localeCompare(b, "en"))); console.log("a".localeCompare("b", "en-US"), "a".localeCompare("A", "en-GB"), "é".localeCompare("e", "en"));
}
// Compare numbers.
{
const f = ["f10", "f9", "F1", "f01", "f1", "f1.5", "f100", "g2", "é2", "e10"]; console.log(f.sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))); console.log(f.sort((a, b) => a.localeCompare(b, "en", { numeric: true, sensitivity: "base" })));
}
// Sensitivity.
{
const w = ["a", "A", "á", "Á", "b", "ab", "a b", "a-b", "", "a1", "a01"];
for (const sensitivity of ["base", "accent", "case", "variant"]) console.log(sensitivity, w.map((a) => w.map((b) => a.localeCompare(b, "en", { sensitivity })).join()).join(" "));
for (const o of [{ caseFirst: "upper" }, { caseFirst: "lower" }, { caseFirst: "false" }, { ignorePunctuation: true }, { ignorePunctuation: false }, { numeric: false }, { usage: "sort" }, { localeMatcher: "lookup" }, {}, undefined, { numeric: 1, sensitivity: undefined }]) console.log(w.map((a) => w.map((b) => a.localeCompare(b, "en", o)).join()).join(" "));
}
// Other languages.
{
const s = ["z", "ö", "o", "ä", "a", "å", "y", "ü", "ll", "lz", "ch", "cz", "ñ", "n"]; for (const l of ["de", "sv", "es", "cs", "da", "fr-CA", "en-AU", "tr", "de-DE"]) console.log(l, s.toSorted((a, b) => a.localeCompare(b, l)).join());
}
// Wrong ones.
{
for (const l of ["", "x", "en_US", "e1", "englishlanguage", "-en", "a-b"]) try { console.log(l, "a".localeCompare("b", l)); } catch (e) { console.log(l, e.name); }
try { "a".localeCompare("b", "en", { sensitivity: "none" }); } catch (e) { console.log(e.name); }
try { "a".localeCompare("b", "en", null); } catch (e) { console.log(e.name); }
}
// Options in a variable and from JSON.
{
const how = JSON.parse('{"numeric":true}'); const by = (o) => (a, b) => a.localeCompare(b, "en", o); console.log(["a10", "a2"].sort(by(how)), ["a10", "a2"].sort(by({ numeric: false })), ["a10", "a2"].sort(by()));
}
// As callback.
{
console.log(["a", "b"].map((x) => "ab".localeCompare(x, ["en", undefined][+(x === "a")])));
}
// Text object.
{
console.log(new String("a10").localeCompare("a9", "en", { numeric: true }), new String("a").localeCompare("b"));
}
// One by many.
{
const x = ["Zoe", "adam", "Émile", "eve", "Bob", "bob", "ánna", "Anna"]; console.log([...x].sort((a, b) => a.localeCompare(b)), [...x].sort((a, b) => a.localeCompare(b, "en", { sensitivity: "base" })), x.filter((n) => n.localeCompare("BOB", "en", { sensitivity: "accent" }) === 0));
}
