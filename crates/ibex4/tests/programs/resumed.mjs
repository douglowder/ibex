// Loops that generators and async functions go on in the middle of.
const show = (...a) => console.log(...a.map((x) => (typeof x === 'function' ? [...x()].join(' ') : x)));

// Some of the places to go on from can't be reached, because the code around them never stops there.
function* never(n) { for (let i = n; i < 10; i++) { let k = 0; for (;;) { if (++k > 0) break; yield 1; } } return 'end'; }
function* handler() { let i = 0; do { i++; try {} catch { yield 5; } } while (i < 2); return i; }
function* neither(n) { if (n > 100) { const x = JSON.parse('nonsense'); for (let i = x; i < 10; i++) { let k = 0; for (;;) { if (++k > 0) break; yield i; } } } yield n; }
function* edge(q) { for (let i = -2147483557; i >= -2147483648; i -= 7) { let k = 0; for (;;) { if (++k > 0) break; yield q; } } }
console.log(never(3).next(), never(11).next(), handler().next(), [...neither(1), ...neither(2)], [...edge(1)]);
try { console.log([...neither(101)]); } catch (e) { console.log(e.name); }
function* outer() { for (const v of handler()) { for (let i = 0; i < 1; i++); try {} catch { yield v; } } yield 'last'; }
show(outer);

// Everything a loop can do between two stops.
function* nested(n) { for (let i = 0; i < n; i++) { if (i === 1) continue; for (let j = 0; j < 3; j++) { if (j > i) break; yield i * 10 + j; } } }
function* labels() { a: for (let i = 0; ; i++) { for (let j = 0; j < 4; j++) { if (j === 2) continue a; if (i === 3) break a; const x = yield i + '' + j; if (x) i += x; } } yield 'out'; }
function* rounds() { let i = 0; do { yield i; i += 2; } while (i < 7); let s = 0; while (s < 20) { s += i; if (s % 2) yield s; yield -s; } return s; }
function* tries(n) { for (let i = 0; i < n; i++) { try { yield i; if (i === 2) throw new Error('two'); yield i + 0.5; } catch (e) { yield e.message; } finally { yield 'f' + i; if (i === 3) break; } } }
function* tree(n) { if (n > 0) { yield* tree(n - 1); yield n; yield* tree(n - 1); } }
show(() => nested(5)); show(labels); show(rounds); show(() => tries(6)); show(() => tree(4));
const it = labels(); show(it.next().value, it.next(1).value, it.next(1).value, it.next().value, it.next().value, it.next().value, it.next().done);
const cut = tries(3); show(cut.next().value, cut.return(9).value, cut.next().done, cut.next().value);

// The text that a loop makes is finished once, though a later loop only passes it on.
function* cells(q, s) { for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) { if (s.charCodeAt(q & 7) === 95) continue; yield j; } for (let k = 0; k < 4; k++); }
function text(q, s) { let n = 0, o = ''; for (const x of cells(q, s)) { if (n < 40) o += ' ' + x; if (++n > 300) break; } return n + o; }
console.log(text(3, 'abcdefgh'), text(5, 'abc_e_gh'), text(3, 'abc_e_gh'));
const LOG = [], T0 = new Int32Array(16);
function* guarded(n) { try { for (let i = 0; i < n; i++) { yield i; for (let j = 0; j < T0.length; j++) LOG.push(j); } } catch { yield 'no'; } }
let all = ''; for (const x of guarded(3)) all += ' ' + x; console.log(all, LOG.length);

async function steps(n) { let s = ''; for (let i = 0; i < n; i++) { if (i % 3 === 1) continue; try { s += await i; if (i === 3) throw 'three'; for (let j = 0; j < i; j++) { await null; s += '.'; if (j === 1) break; } } catch (e) { s += e; await 0; } finally { s += await '|'; } } return s; }
async function waits() { let n = 0; do { n += await 1; if (n === 2) continue; for (const x of [1, 2]) { if (await (x === n)) break; n += 0.25; } } while (n < 5); return n; }
console.log(await steps(8), await waits());
