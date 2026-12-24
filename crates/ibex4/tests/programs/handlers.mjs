// A generator that catches what goes wrong inside it, while the loop around it keeps its own values.
const check = (x) => { if (x === 4 || x === 'd') throw new RangeError('bad ' + x); return x; };
function* careful(list) { try { for (let i = 0; i < list.length; i++) { check(list[i]); yield list[i]; } } catch (e) { } }
function* telling(list) { let i = 0; try { while (i < list.length) { yield check(list[i]); i++; } } catch (e) { yield e.message + ' at ' + i; } }
const lists = [[], [4], [1, 4, 2], [1, 2, 3, 4, 5], [1.5, 2.5, 4, 1], [1, 2, 3], ['a', 'b', 'c', 'd', 'e']];
function texts(list) { let o = ''; for (const x of careful(list)) o += ' ' + x; return o; }
function sums(list) { let n = 0, k = 1; for (const x of careful(list)) { n += k * list.length; k = k * 3 + n; } return n + ':' + k; }
function halves(list) { let n = 0.5, m = 1; for (const x of careful(list)) { n = n * 1.5 + m; m /= 2; } return n + ':' + m; }
function lasts(list) { let last, before = null; for (const x of careful(list)) { before = last; last = [x, before]; } return JSON.stringify([last, before]); }
function told(list) { let o = '', n = 0; for (const x of telling(list)) { o += x + ','; n++; } return o + n; }
for (const list of lists) console.log(texts(list), '|', sums(list), halves(list), lasts(list), told(list));
try { let n = 0, o = ''; for (const x of careful([3, 2, 1, 4, 5])) { if (n < 40) o += ' ' + x; n += 2; } console.log(o, n); } catch (e) { }
{ let n = 0, o = ''; for (const x of telling([3, 2, 1, 4, 5])) { if (n < 40) o += ' ' + x; n += 2; } console.log(o, n); }
{ let n = 1; for (const x of careful([3, 2, 4, 5])) { let m = n; for (const y of careful([1, 2, 3, 4])) m += y * x; n = m * 2; } console.log(n); }
