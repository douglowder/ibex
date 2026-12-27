// encodeURI, encodeURIComponent and what undoes them.
const any = (x) => [x][Math.random() < 2 ? 0 : 1];
const say = (f) => { try { console.log(f()); } catch (e) { console.log(e.name + ": " + e.message, e instanceof URIError); } };
let all = "";
for (let i = 0; i < 0x180; i++) all += String.fromCharCode(i);
const texts = ["", "abc", "a b&c=d/e?f#g", "100%", "ä€𝒳", all, "-_.!~*'()", ";/?:@&=+$,#", "漢字\ud83d\ude00", "a\ud83d", "\ude00b", "\ud83d\ud83d\ude00"];
for (const f of [encodeURI, encodeURIComponent, decodeURI, decodeURIComponent]) for (const s of texts) say(() => f(s));
for (const s of texts) say(() => decodeURIComponent(encodeURIComponent(s)) === s && decodeURI(encodeURI(s)) === s);
const coded = ["%41%42", "%c3%A4", "%E2%82%AC", "%F0%9F%98%80", "%2F%3f%23%24%26%2B%2C%3A%3B%3D%40", "%", "%4", "%4g", "%g4", "%80", "%C3", "%C3%", "%C3%28", "%C0%80", "%ED%A0%80", "%F4%90%80%80", "%F8%88%80%80%80", "%E2%82", "a%20b%0Ac", "%ff", "ä%C3%A4漢", "%C3a%A4", "%25%32%35", "%00"];
for (const s of coded) { say(() => decodeURIComponent(s)); say(() => decodeURI(any(s))); }
say(() => encodeURIComponent()); say(() => encodeURIComponent(null) + encodeURI(5.5) + decodeURI(true) + decodeURIComponent(["%41", 2])); say(() => encodeURIComponent({ toString: () => "a b" }));
say(() => encodeURIComponent(any(Symbol("x")))); say(() => encodeURIComponent.name + encodeURIComponent.length + typeof decodeURI); say(() => [" a", "b "].map(encodeURIComponent).join()); say(() => ["%20a"].map(any(decodeURIComponent)).join());
const s = any("x y"); say(() => encodeURIComponent(s) + encodeURIComponent(s + s) + encodeURI(s.repeat(50)).length); say(() => decodeURIComponent("%C3%A4".repeat(100)).length);
