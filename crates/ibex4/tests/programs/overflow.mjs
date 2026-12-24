// Calls that never end, going through the runtime.
const t = (n, f) => { try { console.log(n, f()); } catch (e) { console.log(n, e.name + ': ' + e.message.split('\n')[0]); } };
t('toString self', () => { const o = { toString() { return `<${o}>`; } }; return `${o}`; });
t('toJSON self', () => { const o = { toJSON() { return JSON.stringify(o); } }; return JSON.stringify(o); });
t('sort', () => { const f = (x) => [2, 1].sort((p, q) => f(x) - 1); return f(1); });
t('replace', () => { const f = (x) => x.replace(/a/, () => f(x)); return f('a'); });
t('mapdeep', () => { const f = (x) => new Map([[1, 2]]).forEach(() => f(x)); return f(1); });
t('valueOf', () => { const o = { valueOf() { return +o; } }; return +o; });
