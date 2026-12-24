// Repeated groups: how many rounds there may be, rounds that take nothing, and what groups hold after a round that failed.
const texts = ['', 'c', 'ab', 'abc', 'ababc', 'abababc', 'ababababc', 'abababab', 'xabab', 'aab', 'acbd', 'acbcad', 'aac', 'b', 'bc', 'xbc', 'abab ab', 'aaaa', 'aaaab', 'cbcbc'];
const all = (name, re) => { const out = []; for (const t of texts) { const m = re.exec(t); out.push(m === null ? '-' : m.index + ':' + m.join('|')); } console.log(name, out.join(' ')); };
all('two', /^(?:ab){2}c/); all('two or three', /^(?:ab){2,3}c/); all('one or two', /^(?:ab){1,2}c/); all('at least two', /^(?:ab){2,}c/); all('at most two', /^(?:ab){0,2}/); all('one or two at the end', /(?:ab){1,2}/); all('three of two kinds', /^(?:a|b){3}/);
all('more than two', /^(?:ab){3,}/); all('up to three', /x(?:ab){0,3}/); all('four', /(?:ab){4}/); all('five', /(?:ab){5}/); all('two pairs', /^(?:(?:ab){2}){2}/);
all('nothing', /^(?:a?){3}/); all('nothing again', /(?:a?)*/); all('nothing after x', /x(?:a?b?)*/); all('nothing, twice', /^(?:a*?){2}/); all('nothing or b', /(?:a*|b)*/);
all('last round', /^(?:([ab])c)+/); all('last round, two', /(?:(a)|(b)c)+/); all('last of three', /^(?:([abc])b){1,3}/); all('inner', /^(?:(a)(b)?)+/); all('kept', /^(?:(a)c|(b)d)+/);
all('behind one', /(?<=[^x])c/); all('behind two', /(?<=[^x]b)c/); all('behind three', /(?<=[^x][^x]b)c/); all('not behind', /(?<!a)b/); all('not behind two', /(?<!ab)c/); all('behind a', /(?<=a)b/); all('not behind any', /(?<![^x])a/);
