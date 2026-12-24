// A call of the function itself inside `try` isn't its end: its errors are still caught here.
function caught(n) { if (n === 0) throw new Error('deep'); try { return caught(n - 1); } catch (e) { return `${n} ${e.message}`; } }
function finished(n, log) { if (n === 0) return 'end'; try { return finished(n - 1, log); } finally { log.push(n); } }
function around(n) { try { if (n === 0) null.x; return around(n - 1); } catch (e) { if (n < 2) throw new RangeError('from ' + n); return e.message; } }
const log = []; console.log(caught(3), caught(1), finished(3, log), log.join(), around(4));
// The same for conditions, loops over iterators that have to be closed, and what `finally` still has to do.
const more = [];
function chosen(n) { if (n < 0) throw new Error('below'); try { return n > 5 ? chosen(n - 5) : n > 2 ? n : chosen(n - 3); } catch (e) { return n + ':' + e.message; } }
function every(n, list) { for (const x of list) { if (x > n) return every(n + 1, list); more.push(x); } return n; }
function* count(n) { try { yield n; } finally { more.push('closed ' + n); } }
function closes(n) { for (const x of count(n)) { if (n > 0) return closes(n - 1); return x; } }
console.log(chosen(12), chosen(7), chosen(1), every(0, [1, 2, 3]), closes(2), more.join());
