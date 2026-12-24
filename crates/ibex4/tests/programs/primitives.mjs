// Assigning properties of numbers, booleans and text, which throws.
const t = (n, f) => { try { console.log(n, f()); } catch (e) { console.log(n, e.name + ': ' + e.message); } };
const vals = [5, -0, 1.5, NaN, 'text', '', true, false, null, undefined];
for (const v of vals) {
  t('name', () => { v.x = 1; return 'ok'; }); t('elem', () => { v[0] = 1; return 'ok'; }); t('far', () => { v[9] = 1; return 'ok'; }); t('length', () => { v.length = 1; return 'ok'; });
  const k = 'dyn' + String(v).length; t('dyn', () => { v[k] = 1; return 'ok'; }); t('method', () => { v.toFixed = 1; return 'ok'; });
}
t('lit', () => { 'abc'.x = 1; }); t('num', () => { (5).x = 1; }); t('inc', () => { const s = 'q'; s.n++; }); t('nested', () => { const o = { s: 'text' }; o.s.x = 1; });
