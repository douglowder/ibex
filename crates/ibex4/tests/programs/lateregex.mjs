// Patterns only known at run time, on texts that make a simple matcher go back again and again.
const make = (p, f = "") => new RegExp(p, f);
const say = (re, s) => { const m = re.exec(s); return m ? m.index + ':' + JSON.stringify([...m]) : 'none'; };
const long = 'a'.repeat(40), few = 'a'.repeat(14), path = 'src/' + 'dir/'.repeat(100) + 'file.name.tsx', words = 'word '.repeat(12);
const list = [['^.*[^/]*\\.ts$', path], ['^.*[^/]*\\.tsx$', path], ['a*a*a*b', long], ['a*?a*?a*?b', long], ['(a+)+b', few], ['(?:a+a+)+$', long], ['(\\w+\\s?)*:', 'word word word wo'], ['\\s+$', ' '.repeat(300) + 'x'], ['(.*?),(.*?);', 'x,'.repeat(150)], ['^(?:.*\\.)?(js|json)$', 'a.b.c.json'], ['(a*)*c', few], ['(?:a|a?)+$', 'aaaaab'], ['(x+x+)+y', 'x'.repeat(14)], ['.*.*.*=.*', words]];
for (const [p, t] of list) { const r = say(make(p), t); console.log(p, r.length > 90 ? r.length + r.slice(0, 40) : r); }
for (const p of ['\\.(?:js|json)$', '[ab]c?$', '(?:x|yz)$', 'é$', '\\w{2}$', '(?:ab){2}$', 'a$(?!b)', '(a|b$)', '\\bfoo$', 'ß$', '^$', '$', 'a?$', '(?=.*b$)a'])
  for (const f of ['', 'i', 'g', 'm', 'u', 'y']) console.log(p, f, ['a.js', 'b.json', 'x.JS', 'abc', 'ab', 'xyz', 'é', 'É', 'abab', 'foo', 'a foo\n', '', '→é', '→.js', 'ẞ', 'ab\nx.js'].map((s) => say(make(p, f), s)).join(' '));
