// `yield*` hands everything on to an iterator that the program made: what is sent, thrown, and returned.
const got = [], make = (extra) => ({ [Symbol.iterator]() { let n = 0; return { next(x) { got.push('next ' + x); return { value: n++, done: n > 3 }; }, ...extra }; } });
const show = (f) => { try { return JSON.stringify(f()); } catch (e) { return e instanceof Error ? e.name + ': ' + e.message : 'threw ' + e; } };
const kinds = {
  plain: {},
  closes: { return(x) { got.push('return ' + x); return { value: x, done: true }; } },
  replaces: { return(x) { got.push('return ' + x); return { value: 'other', done: true }; } },
  refuses: { return(x) { got.push('return ' + x); return { value: 'not yet', done: false }; } },
  wrong: { return() { return 5; } },
  catches: { throw(e) { got.push('throw ' + e); return { value: 'caught ' + e, done: false }; }, return(x) { got.push('return ' + x); return { value: x, done: true }; } },
  ends: { throw(e) { return { value: 'ended by ' + e, done: true }; } },
};
function* through(it) { try { const r = yield* it; got.push('result ' + r); return r; } finally { got.push('left'); } }
for (const [name, extra] of Object.entries(kinds)) {
  for (const way of ['next', 'return', 'throw']) {
    got.length = 0; const g = through(make(extra)), out = [show(() => g.next('first'))];
    out.push(show(() => g[way]('X')), show(() => g.next('after')), show(() => g.next()), show(() => g.next()));
    console.log(name, way, out.join(' '), '|', got.join());
  }
}
for (const list of [[1, 2, 3], 'abc', new Set([1, 2])]) { const g = through(list); console.log(show(() => g.next('a')), show(() => g.throw('T')), show(() => g.next())); const h = through(list); h.next(); console.log(show(() => h.return('R')), show(() => h.next())); }
function* inner() { try { const x = yield 1; got.push('inner ' + x); yield 2; } catch (e) { got.push('inner caught ' + e); yield 'again'; } finally { got.push('inner left'); } return 'done'; }
got.length = 0; { const g = through(inner()); console.log(show(() => g.next()), show(() => g.next('s')), show(() => g.throw('T')), show(() => g.next()), got.join()); } got.length = 0; { const g = through(inner()); g.next(); console.log(show(() => g.return('R')), show(() => g.next()), got.join()); }
