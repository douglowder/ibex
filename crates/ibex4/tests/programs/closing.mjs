// How a loop over an iterator that the program made ends early, and what goes wrong then.
const got = [], make = (extra) => ({ [Symbol.iterator]() { let n = 0; return { next() { got.push('next'); return { value: n++, done: n > 3 }; }, ...extra }; } });
const show = (f) => { try { return JSON.stringify(f()); } catch (e) { return e instanceof Error ? e.name + ': ' + e.message : 'threw ' + e; } };
const kinds = { plain: {}, closes: { return(x) { got.push('return ' + x); return { value: x, done: true }; } }, wrong: { return() { got.push('return'); return 5; } }, none: { return: undefined }, throws: { return() { got.push('return'); throw new RangeError('closing'); } } };
const ways = {
  end: (it) => { let s = 0; for (const x of it) s += x; return s; },
  break: (it) => { let s = 0; for (const x of it) { s += x; if (x === 1) break; } return s; },
  return: (it) => { for (const x of it) if (x === 1) return 'found'; return 'none'; },
  throw: (it) => { for (const x of it) if (x === 1) throw new Error('body'); return 'none'; },
  continue: (it) => { let s = 0; outer: for (let k = 0; k < 2; k++) for (const x of it) { s += x; if (x === 1) continue outer; } return s; },
  first: (it) => { const [a] = it; return a; }, two: (it) => { const [a, , ...b] = it; return [a, b]; }, four: (it) => { const [a, b, c, d] = it; return [a, b, c, d]; }, spread: (it) => [...it, 'x'], from: (it) => Array.from(it, (x) => x * 2), set: (it) => new Set(it).size, max: (it) => Math.max(...it),
  fromThrows: (it) => Array.from(it, (x) => { if (x === 1) throw new Error('mapping'); return x; }),
  finally: (it) => { try { for (const x of it) if (x === 1) return 'early'; } finally { got.push('after'); } }, nested: (it) => { for (const x of it) for (const y of it) if (y === 1) return x + y; },
};
for (const [name, extra] of Object.entries(kinds)) for (const [way, f] of Object.entries(ways)) { got.length = 0; console.log(name, way, show(() => f(make(extra))), '|', got.join()); }
