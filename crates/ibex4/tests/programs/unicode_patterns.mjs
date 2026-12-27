// Unicode properties inside classes, negated, and with other flags.
const any = (x) => [x][Math.random() < 2 ? 0 : 1];
const say = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ": " + e.message.replace(/^.*: /, "")); } };
const text = "Ünïcode, 3 × 4 = Ⅻ! „Größe“ — naïve_Straße\n١٢٣ हिन्दी 漢字かな 🎉👍🏽 ﬁ ʰ ͅ ẞß ǅ a1_$ \u00a0\u2028x";
say(() => text.split(/[\n\r\p{Z}\p{P}]+/u).join("|")); say(() => text.match(/\p{L}+/gu).join("|")); say(() => text.match(/[\p{L}\p{N}_$]+/gu).join("|"));
say(() => text.match(/\p{General_Category=Uppercase_Letter}/gu).join("")); say(() => text.match(/\p{gc=Nd}+/gu).join("|")); say(() => text.match(/[^\p{L}\s]+/gu).join("|"));
say(() => text.match(/\P{L}+/gu).join("|")); say(() => text.match(/[\P{L}]+/gu).length); say(() => text.match(/[^\P{L}]+/gu).join("|"));
say(() => text.match(/\p{Lu}/giu).join("")); say(() => text.match(/\P{Lu}/giu).join("")); say(() => text.match(/[^\p{Lu}]/giu).join("")); say(() => text.match(/[^\P{Lu}]/giu)?.join(""));
say(() => text.match(/\p{Ll}/giu).join("")); say(() => text.match(/\p{Lt}/giu).join("")); say(() => text.match(/[\p{Lu}\d]/giu).join(""));
say(() => text.match(/\p{Emoji_Presentation}\p{Emoji_Modifier}?/gu).join("|")); say(() => text.match(/\p{ID_Start}\p{ID_Continue}*/gu).join("|"));
say(() => text.replace(/\p{Mn}|\p{Mc}/gu, "")); say(() => text.search(/\p{Nl}/u)); say(() => /^\p{Lu}\p{Ll}+$/u.test("Straße")); say(() => /^\p{Lu}\p{Ll}+$/u.test("straße"));
say(() => /[-\p{L}]+/u.exec("--ab-")[0]); say(() => /[\p{L}-]+/u.exec("  ab-c ")[0]); say(() => /[a-z-\p{Lu}]+/u.exec("..ab-C.")[0]); say(() => /[\]\p{L}\\]+/u.exec("a]\\b")[0]);
const re = /\p{L}(?<rest>\p{L}*)/gu; say(() => re.source + re.flags + String(re)); say(() => [...any(text).matchAll(re)].map((m) => m.groups.rest).join()); say(() => new RegExp(re.source, "u").exec("..xyz")[0]);
say(() => new RegExp("\\p{Lu}", "u").test("É")); say(() => new RegExp(re, "u").source); say(() => /\p{L}/.test("p{L}")); say(() => /\p{L}+/v.exec("..äb")[0]); say(() => /[\p{L}\d]+/v.exec("..ä9b")[0]);
say(() => any("aé漢").split(/\p{L}/u).length); say(() => any("abc def").split(/\p{Zs}/u).join("+")); say(() => /\p{L}/u.exec("\ud83d")); say(() => /\p{Cs}/u.exec("a\ud83db").index);
for (const s of ["abc", "ÀÉ", "漢字", "a b", "", "9x"]) console.log(/^\p{L}+$/u.test(s), /^[\p{L}\p{Nd}]*$/u.test(s), s.replace(/\P{L}/gu, "."));
