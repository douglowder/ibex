// Results of `exec` and `match` that are only looked at, and others that have to be arrays.
const log = [];
const show = (...x) => log.push(x.map((v) => (v === undefined ? 'undefined' : v === null ? 'null' : JSON.stringify(v))).join(' '));
const attempt = (f) => {
  try {
    show(f());
  } catch (e) {
    show(e.name, e.message);
  }
};

// Groups that may be missing, and numbers beyond the last group.
for (const s of ['ab12', 'x', 'q7', '', '99', 'é12', 'ab€9', 'ß' + 'x'.repeat(40) + '123456789']) {
  const m = /([a-z€]+)(\d+)?/.exec(s);
  if (m) show(m[0], m[1], m[2], m[3], m.index, m.input, m[1].length);
  else show('no', s);
  const n = s.match(/(\d)(\d)?$/);
  show(n && n[1], n ? n[2] : '-', n?.[1], n?.index, n === null, n == null, !n);
}
// Optional chains, defaults and patterns.
for (const s of ['2024-05-06', '1-2-3', 'k=v', '--']) {
  const [, y = 'none', m, d = '0'] = s.match(/^(\d+)-(\d+)(?:-(\d\d))?/) ?? [];
  show(y, m, d);
  const hit = /^(\d+)-(\d+)-(\d+)$/.exec(s);
  if (hit !== null) {
    const [all, a, b, c] = hit;
    show(all, +a + +b + +c);
  }
  const { index, input } = /[-=]/.exec(s);
  show(index, input);
}
// One that's never there.
attempt(() => /q/.exec('abc')[0]);
attempt(() => 'abc'.match(/q/)[1]);
attempt(() => /q/.exec('abc').index);
attempt(() => {
  const [a] = /q/.exec('abc');
  return a;
});
attempt(() => {
  const [a] = 'abc'.match(/(b)/);
  return a;
});

// A loop that goes on from match to match, by `lastIndex`.
const words = /\s*(?:(\d+)|([a-z]+)|(.))/gy;
let t;
let kinds = '';
while ((t = words.exec('12 abc +5 z!')) !== null) {
  kinds += t[1] !== undefined ? 'n' : t[2] !== undefined ? 'w' : t[3];
  if (t[2] !== undefined && t[2].length > 2) kinds += '<' + t[2] + '@' + t.index + '-' + words.lastIndex + '>';
}
show(kinds, words.lastIndex);
// The last result, after the loop.
let last = null;
for (let m; (m = words.exec('a b c')); ) last = m;
show(last && last[2], last.index);
let either = /a(b)?/.exec('ab');
for (let i = 0; i < 3; i++) {
  show(either[1], either.index);
  either = i % 2 ? /a(b)?/.exec('xab') : 'xxa'.match(/a(b)?/);
}
show(either[1], either.index);

// These need an array.
const kept = [];
const keep = (m) => (kept.push(m), m);
show(keep(/(a)(b)?/.exec('ab'))[1], keep(/(a)(b)?/.exec('a'))[2]);
for (const m of kept) show(m.length, m, m.index, Object.keys(m).join());
show(/(x)(y)/.exec('xy').length, /(x)(y)/.exec('xy').slice(1).join('+'), [.../(x)(y)/.exec('xy')]);
show(/(?<k>\w+)=(?<v>\w*)/.exec('a=1').groups.k, 'b=22'.match(/(?<k>\w+)=(?<v>\w*)/).groups.v);
const which = (i) => /(a)(b)(c)/.exec('abc')[i];
show(which(0), which(3), which(4), which('index'), which(1));
const named = (s) => {
  const m = /^(\w+)\s*(.*)$/.exec(s);
  if (!m) return null;
  return { name: m[1], rest: m[2], at: m.index };
};
show(named('do it now'), named('!'), named('one'));
const pass = (m) => (m ? m[1] : 'none');
show(pass(/(a+)/.exec('baa')), pass(/(a+)/.exec('b')), pass(['x', 'y']));
const all = 'a1b22c333'.match(/\d+/g);
show(all, 'abc'.match(/\d+/g), all.length);
let any = 'a1b22'.match(/\d+/g);
if (any.length > 1) any = 'a1b22'.match(/\d+/);
show(any[0], any.index);
// Text that is put together, and what is cut from it long after.
let long = '';
const parts = [];
for (let i = 0; i < 300; i++) {
  long += 'n' + i + '=' + i * i + ';';
  const m = /n(\d+)=(\d+);$/.exec(long);
  if (i % 60 === 7) parts.push(m[1] + ':' + m[2] + ':' + m.index);
}
show(parts);
const first = (s) => {
  const m = s.match(/([^,]*),(.*)/s);
  let junk = 0;
  for (let i = 0; i < 2000; i++) junk += ('' + i).length;
  return m[1] + '|' + m[2].length + '|' + junk;
};
show(first('a,b,c'), first('x'.repeat(100) + ',' + '\n'.repeat(9)), first(',') );
// A method of the program's own with the same name.
class Runner {
  exec(s) {
    return [s, s + s];
  }
}
const pick = (r, s) => r.exec(s);
show(pick(new Runner(), 'u')[1], pick(/(.)(.)/, 'uv')[1]);
// What the pattern is given need not be text.
show(/(l)+/.exec(null)[1], /(\d)(\d)/.exec(4711)[2], /un/.exec(undefined)?.index);
attempt(() => 'abc'.match(/(?:)/)[0]);
attempt(() => 'a1b2'.match(/b(\d)/).index + 1);
const sum = (list) => {
  let n = 0;
  for (const s of list) {
    const m = /^(-?\d+)(px|em)?$/.exec(s);
    if (!m) continue;
    n += m[2] === 'em' ? Number(m[1]) * 16 : Number(m[1]);
  }
  return n;
};
show(sum(['12px', '2em', '-5', 'auto', '7']));
console.log(log.join('\n'));
