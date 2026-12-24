// Text to which one of several pieces is added, and methods called on what may be missing.
const show = (...a) => console.log(...a);
const words = ['one', 'two', 'three', '', 'd\u00e9j\u00e0', '\u4e16\u754c', 'x'.repeat(70)];
const pick = (i) => { let s = ''; for (let k = 0; k < words.length; k++) s += (k + i) % 3 === 0 ? words[k] + k : (k + i) % 3 === 1 ? '<' + words[k] + '>' : words[k]; return s; };
for (let i = 0; i < 3; i++) show(pick(i));
const chars = (n) => { let s = ''; for (let p = 0; p < n; p += 997) s += p < 0x10000 ? String.fromCharCode(p) : String.fromCharCode(0xd800 + ((p - 0x10000) >> 10), 0xdc00 + ((p - 0x10000) & 0x3ff)); return s; };
const c = chars(200000); let h = 0; for (let i = 0; i < c.length; i++) h = h * 31 + c.charCodeAt(i) | 0; show(c.length, h);
const tag = (n, x) => '<' + n + (x === undefined ? '' : ' x="' + x + '"') + (x === null ? '/>' : '>'); show(tag('a'), tag('b', 1), tag('c', null), tag('d', words[5]));
const sign = (n) => (n < 0 ? '-' + -n : n > 0 ? '+' + n : 'zero') + '!'; show([-2, 0, 3.5].map(sign).join());
const both = (a, b) => (a ? 'a' + b : b + 'a') + (b ? '1' + a : a + '2'); show(both('', ''), both('x', ''), both('', 'y'), both('x', 'y'));
const order = []; const say = (x) => { order.push(x); return x; }; const t = (f) => (f ? say('p') + say('q') : say('r')) + say('s'); show(t(true), t(false), order.join(''));
let g = ''; for (let i = 0; i < 20; i++) { g += i % 4 ? String.fromCharCode(97 + i) : `[${i}]`; if (i % 7 === 6) g += '\n'; } show(g);
const sw = (k) => { let s = 'k'; switch (k) { case 0: s += 'a' + k; break; case 1: s += k + 'b'; break; case 2: s += 'c'; break; default: s += k > 5 ? '>' + k : '?'; } return s + '.'; }; show([0, 1, 2, 3, 9].map(sw).join(' '));
class T { constructor(id) { this.id = id; this.queue = [1, 2]; } name() { return 'T' + this.id; } }
class A extends T { constructor(id) { super(id); this.sum = 0.5; } run(x) { this.sum += x; return this.sum; } }
class B extends T { constructor(id) { super(id); this.count = 3; } run(x) { this.count -= x; return 'B' + this.count; } name() { return super.name() + 'b'; } }
class C extends A { constructor(id) { super(id); this.extra = null; } run(x) { this.extra = x; return super.run(x * 2); } }
const all = [new A(1), new B(2), new C(3)]; const at = (i) => all[i];
for (let i = 0; i < 4; i++) { try { const x = at(i); show(x.run(i), x.name(), x.id, x.queue.length); } catch (e) { show(e.name, e.message); } }
const evil = []; try { at(9).run(evil.push(1)); } catch (e) { show(e.message, evil.length); }
const last = (q) => { let best = q[0]; for (const x of q) if (x.id > best.id) best = x; return best.run(1); }; show(last(all), last([all[0]]), last([all[1], all[0]])); try { last([]); } catch (e) { show(e.message); }
const o = { a: null, b: all[1] }; for (const k of ['a', 'b', 'c']) try { show(o[k].run(2)); } catch (e) { show(e.message); }
const mix = [[3, 1, 2], 'text', new Map([[1, 2]]), new Set([5]), null, undefined]; for (const m of mix) try { show(m.toString()); } catch (e) { show(e.message); }
const inc = [[1, 2], 'abc', undefined]; for (const m of inc) try { show(m.includes('b'), m.indexOf('c'), m.slice(1)); } catch (e) { show(e.message); }
show(all[5]?.run(1), all[0]?.run(1), all[7]?.name?.(), all[1]?.name?.());
