// An error becomes text by way of its name and message, whatever they are, and as one does what it is given.
const t = (n, f) => { let r; try { r = f(); } catch (e) { r = 'throws ' + e.name + ': ' + e.message; } console.log(n, r); };
const said = (s) => ({ toString() { console.log('  said ' + s); return s; } });
class Mine extends Error { get message() { console.log('  message'); return 'mine'; } get name() { return 'Mine'; } }
class Named extends TypeError { constructor(x) { super(x); this.name = said('Named'); } }
class Plain extends RangeError {}
class Deep extends Plain {}
class Own extends Error { toString() { return 'own ' + this.message; } }
t(1, () => String(new Mine('x'))); t(2, () => `${new Mine()}`); t(3, () => new Mine().toString()); t(4, () => [new Mine()].join());
t(5, () => new Named(said('a')).toString()); t(6, () => '' + new Named(said('b'))); t(7, () => new Plain(said('c')).message); t(8, () => new Deep(said('d')) + '!');
t(9, () => String(new Own(said('e')))); t(10, () => [[new Own('f')]] + ''); t(11, () => { const e = new Error('g'); e.message = said('h'); return String(e); });
t(12, () => { const e = new Error('i'); e.name = said('j'); return [e] + ''; }); t(13, () => { const e = new Error(said('k'), { cause: said('l') }); return [e.message, String(e.cause)]; });
t(14, () => new Error({ toString() { throw new RangeError('no text'); } })); t(15, () => new Plain({ toString() { throw new RangeError('no text'); } })); t(16, () => TypeError(said('m')).message);
t(17, () => { const e = new Error('n'); e.message = undefined; return String(e); }); t(18, () => { const e = new Error('o'); e.name = undefined; return String(e); }); t(19, () => { const e = new Error('p'); e.name = ''; return String(e); }); t(20, () => { const e = new Error('q'); e.message = ''; e.name = ''; return `<${e}>`; });
t(21, () => { const e = new Error('r'); e.name = 5; e.message = null; return String(e); }); t(22, () => new Map([[1, new Mine()]]).get(1) + ''); t(23, () => 'x'.concat(new Mine())); t(24, () => new Mine() == 'Mine: mine'); t(25, () => 'a Mine: mine b'.split(new Mine()));
t(26, () => Object.keys({ [new Named('s')]: 1 })); t(27, () => { throw new Named(said('t')); });
