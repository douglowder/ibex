// Regular expressions: what they match, and everything strings do with them.
const show = (name, ...v) => console.log(name + ":", ...v);

// ----- what a match looks like -----
{
  const m = /(\d+)-(\w+)?/.exec("ab 12-xy z");
  show("exec", m[0], m[1], m[2], m.index, m.input, m.groups, m.length);
  console.log(m, /(\d+)-(z)?/.exec("7-"), /q/.exec("abc"));
  const d = /(?<year>\d{4})-(?<month>\d\d)(?<rest>q)?/.exec("on 2024-05-06");
  const { year, month, rest } = d.groups;
  show("named", year, month, rest, d.groups, Object.keys(d.groups), "year" in d.groups);
  console.log(d);
  const at = /b(c)(d)?/d.exec("abc");
  show("indices", at.indices[0], at.indices[1], at.indices[2], at.indices.length);
  show("two names", ["2024-05", "05/2024"].map((s) => /(?<y>\d{4})-(?<m>\d\d)|(?<m>\d\d)\/(?<y>\d{4})/.exec(s).groups.y));
  show("keys", Object.keys(m), JSON.stringify(m), [...m]);
}

// ----- state -----
{
  const re = /o/g;
  show("global", re.test("foo"), re.lastIndex, re.test("foo"), re.lastIndex, re.test("foo"), re.lastIndex);
  const y = /a|b/y;
  y.lastIndex = 1;
  show("sticky", y.test("xab"), y.lastIndex, y.test("xab"), y.lastIndex, y.test("xab"), y.lastIndex);
  re.lastIndex = 5;
  show("beyond", re.exec("foo"), re.lastIndex);
  const plain = /o/;
  plain.lastIndex = 7;
  show("kept", plain.test("foo"), plain.lastIndex);
  let n = 0;
  let m;
  const words = /\w+/g;
  while ((m = words.exec("one two  three")) !== null) n = n * 100 + m.index + m[0].length;
  show("loop", n, words.lastIndex);
  const each = () => /x/g;
  show("fresh", each() === each(), each().test("x"), each().lastIndex);
}

// ----- properties -----
{
  const re = /a\/[/]b/dgimsuy;
  show("flags", re.flags, re.global, re.ignoreCase, re.multiline, re.dotAll, re.unicode, re.sticky, re.hasIndices, re.unicodeSets);
  show("source", re.source, String(re), `${/a/g}`, new RegExp("/").source, new RegExp("[/]/").source, new RegExp("\n").source, new RegExp("").source);
  show("kinds", re instanceof RegExp, typeof re, [/a/g, /b/i], { r: /x/ });
  const own = /z/;
  own.note = "mine";
  show("own", own.note, Object.keys(own), own);
  let why;
  try {
    [/x/][0].source = "y";
  } catch (e) {
    why = e.name;
  }
  show("fixed", why);
}

// ----- making them -----
{
  const part = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  show("escaped", part("a.b*c"), new RegExp(part("a.b*c")).test("xa.b*c"), new RegExp(part("a.b*c")).test("aXbbc"));
  const list = ["a+", "(b)(c)?", "^d$"].map((s, i) => new RegExp(s, "gim".slice(0, i)));
  for (const re of list) show("made", re, re.flags, re.exec("aabd"));
  show("copied", new RegExp(/a/g), new RegExp(/a/g, "i"), new RegExp(/a/g, "").flags, RegExp("x", "y"), new RegExp(undefined, undefined));
  for (const [s, f] of [["(", ""], ["a", "zz"], ["a", "gg"], ["[b-a]", ""], ["a**", ""], ["\\", ""], ["(?<n>a)(?<n>b)", ""], ["a{2,1}", ""], ["\\u{110000}", "u"], ["(?<=a)+", ""], ["]", "u"]]) {
    try {
      show("no error", new RegExp(s, f));
    } catch (e) {
      show("bad", s, f, e.name, e instanceof Error);
    }
  }
}

// ----- strings -----
{
  show("match", "a1b22c333".match(/\d+/g), "abc".match(/\d/g), "abc".match(/b/), "abc".match("c").index, "aaa".match(/a*?/g), "abc".match(/(?:)/g));
  const all = [/b/, /b/g, /(b)(z)?/, "b"].map((p) => "abcb".match(p));
  console.log(all);
  show("search", "abcabc".search(/c/), "abc".search(/z/), "abc".search("b"), "xay".search(/a/g));
  show("split", "a, b,c ,d".split(/\s*,\s*/), "a1b2c3".split(/(\d)/), "abc".split(/(?:)/), "".split(/x/), "".split(/(?:)/), "a,b,c".split(/,/, 2));
  show("split", "aXbxc".split(/x/i), "a1b".split(/(\d)(z)?/), "test".split(/t/), "abab".split(/(?=b)/), "a,b".split(/,/y), "a b".split(/ /, 0), "😀a".split(/(?:)/u));
  show("all", [..."a1b2".matchAll(/([a-z])(\d)/g)].map((m) => m[1] + m[2] + m.index));
  for (const m of "k=v; q=w".matchAll(/(?<k>\w)=(?<v>\w)/g)) show("pair", m.groups.k, m.groups.v, m.index);
  show("all", [..."aXa".matchAll("a")].length, [..."ab".matchAll(/(?:)/g)].map((m) => m.index));
  try {
    "a".matchAll(/a/);
  } catch (e) {
    show("all", e.name);
  }
}

// ----- replacing -----
{
  show("text", "x-y-z".replace(/-/g, "+"), "x-y-z".replace(/-/, "+"), "x-y-z".replace("-", "+"), "x-y-z".replaceAll("-", "+"), "x-y-z".replaceAll(/-/g, "+"));
  show("parts", "John Smith".replace(/(\w+)\s(\w+)/, "$2, $1 [$&] $$ $3 [$`] [$'] $0 $10 $01 $"));
  show("parts", "2024-05".replace(/(?<y>\d+)-(?<m>\d+)/, "$<m>/$<y>$<q>$<"), "ab".replace(/(a)/, "$<a>"), "abc".replace("b", "[$&$`$'$$$1]"), "aaa".replaceAll("a", "$&$&"));
  show("empty", "abc".replace(/(?:)/g, "-"), "abc".replaceAll("", "-"), "😀".replace(/(?:)/gu, "-"), "".replace(/(?:)/g, "x"), "abc".replace(/x*/g, "."));
  show("called", "aBc".replace(/[A-Z]/g, (c) => "_" + c.toLowerCase()), "x1y22".replace(/([a-z])(\d+)/g, (m, a, b, at, s) => `${b}${a}@${at}/${s.length};`));
  show("called", "abc".replace("b", (m, at, s) => m + at + s), "a.b.a".replaceAll("a", (m, at) => at), "abc".replace("z", () => "no"), "abc".replace(/(?:)/g, () => "-"), "".replace(/^/, () => "x"));
  show("named", "a=1,b=2".replace(/(?<k>\w)=(?<v>\d)/g, (...a) => a[a.length - 1].k + a[a.length - 1].v + a.length));
  show("kinds", "a1".replace(/\d/, (d) => d * 2), "a1".replace(/(z)?\d/, (m, z) => z), "a1".replace(/\d/, () => null), "a1".replace(/\d/, 7), "a1".replace(/\d/, undefined));
  const y = /a/y;
  show("sticky", "aab".replace(y, "x"), y.lastIndex, "aab".replace(y, () => "y"), y.lastIndex, "aab".replace(y, "z"), y.lastIndex, "aab".replace(/a/gy, () => "q"), "baa".replace(/a/gy, "q"));
  const inner = "a-b".replace(/\w/g, (c) => c + "1,2".replace(/\d/g, (d) => +d + 1));
  show("nested", inner);
  const by = [/a/g, "a", /(a)(b)?/];
  const how = ["<$&>", (m) => `(${m})`];
  for (const b of by) for (const h of how) show("mixed", "abab".replace(b, h));
  try {
    "a".replaceAll(/a/, "b");
  } catch (e) {
    show("one", e.name);
  }
  let calls = 0;
  try {
    "aaa".replace(/a/g, () => {
      if (++calls === 2) throw new Error("stop");
      return "b";
    });
  } catch (e) {
    show("thrown", e.message, calls);
  }
}

// ----- the language of patterns -----
{
  const cases = [
    [/^b/m, "a\nb"], [/a$/m, "a\nb"], [/a.b/, "a\nb"], [/a.b/s, "a\nb"], [/a[^]b/, "a\nb"], [/\bfoo\b/, "a foo b"], [/\Boo/, "foo"], [/(a)|(b)/, "b"],
    [/(?:a|ab)(?:c|bcd)(d*)/, "abcd"], [/(z)((a+)?(b+)?(c))*/, "zaacbbbcac"], [/(?=(a+))a*b\1/, "baaabac"], [/(.*?)a(?!(a+)b\2c)\2(.*)/, "baaabaac"], [/(a*)*/, "b"],
    [/(?<=\$)\d+/, "cost $42"], [/(?<!\$)\b\d+/, "cost $42 or 7"], [/(?<=(\d+)(\d+))$/, "1053"], [/(\w)\1/, "hello"], [/\k<a>(?<a>x)/, "x"], [/a{2,3}?/, "aaaa"], [/a{2,3}/, "aaaa"],
    [/x{0}y/, "xy"], [/[\d-x]+/, "1-x"], [/[^a-c]+/, "abcdef"], [/[]/, "a"], [/\cA/, "\x01"], [/\0/, "\0"], [/\x41\u0042/, "AB"], [/\101/, "A"], [/a{,2}/, "a{,2}"], [/\p{L}/, "p{L}"],
    [/😀/, "a😀"], [/^.$/, "😀"], [/^.$/u, "😀"], [/[😀-😂]/u, "😁"], [/\u{1F600}/u, "😀"], [/\ud83d/, "😀"], [/\ud83d/u, "😀"], [/[^x]/u, "😀"], [/\p{Alphabetic}+/u, "1éß2"], [/\P{ASCII}/u, "aé"],
    [/É/i, "é"], [/[à-ý]+/i, "ÀÉÝ"], [/\w/iu, "\u017f"], [/\w/i, "\u017f"], [/[^\W]/iu, "\u017f"], [/ß/i, "ẞ"], [/ß/iu, "ẞ"], [/µ/i, "Μ"], [/k/iu, "\u212a"], [/(?i:a)b/, "Ab"], [/(?i:a)b/, "AB"], [/(?-i:a)b/i, "aB"],
  ];
  for (const [re, s] of cases) {
    const m = re.exec(s);
    show(String(re), m && m.index, m && [...m]);
  }
}

// ----- as programs use them -----
{
  const tokens = [["num", /\d+(?:\.\d+)?/y], ["name", /[a-z_]\w*/iy], ["op", /[-+*/=()]/y], ["space", /\s+/y]];
  const lex = (s) => {
    const out = [];
    for (let at = 0; at < s.length; ) {
      let found = false;
      for (const [kind, re] of tokens) {
        re.lastIndex = at;
        const m = re.exec(s);
        if (m) {
          if (kind !== "space") out.push(kind + ":" + m[0]);
          at = re.lastIndex;
          found = true;
          break;
        }
      }
      if (!found) throw new SyntaxError("bad input at " + at);
    }
    return out.join(" ");
  };
  show("lexer", lex("x1 = (y + 3.25) * foo_bar"));
  const page = "<h1>Hi {{ name }}</h1>{{#if x}}<b>{{x}}</b>{{/if}}";
  show("template", page.replace(/\{\{\s*(\w+)\s*\}\}/g, (m, k) => ({ name: "Ann", x: "yes" })[k] ?? m));
  const url = /^(?:([a-z]+):)?(?:\/\/([^/?#:]*)(?::(\d+))?)?([^?#]*)(?:\?([^#]*))?(?:#(.*))?$/i.exec("https://example.com:8080/a/b?q=1&r=2#top");
  show("url", url.slice(1));
  show("query", Object.fromEntries("q=1&r=2".split("&").map((p) => p.split(/=/))));
  show("camel", "some-css-name".replace(/-(\w)/g, (_, c) => c.toUpperCase()), "someCamelName".replace(/([A-Z])/g, "-$1").toLowerCase());
  show("trim", "  a  b  ".replace(/^\s+|\s+$/g, "").replace(/\s+/g, " "));
  show("csv", '1,"a, b",3'.match(/("[^"]*"|[^,]+)/g));
  show("numbers", "1234567.891".replace(/\B(?=(\d{3})+(?!\d))/g, ","));
  let total = 0;
  for (let i = 0; i < 300; i++) total += `item-${i % 7}: ${i}`.replace(/(\d+): (\d+)/, "$2$1").length + (/[4-6]$/.test(String(i)) ? 1 : 0);
  show("total", total);
  const deep = "a".repeat(20000);
  show("long", /^(a|b)*$/.test(deep), /(?:a+)+b/.test("aaaaaaaaaaaaaaaa"), /^[^b]*$/.test(deep), deep.replace(/a/g, "bb").length);
}

// ----- arrays with names -----
{
  const a = [1, 2, 3];
  a.label = "abc";
  a.count = 2;
  a.count++;
  show("names", a, a.label, a.count, a.length, Object.keys(a), "label" in a, "other" in a, a.other);
  const seen = [];
  for (const k in a) seen.push(k);
  show("names", seen, JSON.stringify(a), a.hasOwnProperty("label"), a.hasOwnProperty("1"), a.hasOwnProperty("9"), a.slice().label);
  delete a.label;
  show("names", a.label, Object.keys(a));
  const key = ["x", "y"][a.length - 3];
  const b = ["p"];
  b[key] = 5;
  b["0"] = "q";
  show("names", b.x, b.y, b[key], b[0], b);
  const m = new Map([[1, 2]]);
  m.title = "map";
  show("names", m, m.title, m.size);
}
