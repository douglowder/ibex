// Texts that can only be one of a few, kept and compared.
const names = ['alpha', 'beta', 'gamma'];
const kept = [];
const old = { a: [], m: new Map(), s: new Set(), o: {} };
for (let i = 0; i < 3000; i++) old.a.push({ i });
for (let i = 0; i < 6; i++) {
  const n = names[i % 3];
  const t = 'on' + n[0].toUpperCase() + n.slice(1), u = n + '!' + i % 2, w = `${n}-${n}`, z = i % 2 ? n + 'x' : undefined;
  kept.push(t); old.a.push({ t, u }); old.m.set(t, i); old.m.set(w, i); old.s.add(z); old.o[t] = i; old.o[w + 'k'] = z;
  console.log(t === 'onAlpha', t === kept[0], w === 'beta-beta', old.m.get('onGamma'), old.m.has(w), z === 'betax', kept.indexOf(t), kept.includes('on' + 'Beta'));
  switch (t) { case 'onAlpha': console.log('A'); break; case 'onBeta': console.log('B'); break; default: console.log(t) }
}
console.log(old.a.slice(3000), [...old.m], [...old.s], old.o);
const two = (a, b) => a + '.' + b;
const pairs = []; for (const a of ['p', 'qq']) for (const b of ['r', 'ss']) { const x = two(a, b); pairs.push(x); console.log(x, x === 'qq.r', x == pairs[0], x < 'q', x.length) }
console.log(pairs.join(), pairs.indexOf('qq.ss'), new Set(pairs).size);
const part = (s) => s.slice(0, 3); console.log(names.map(part).join(), names.map(part).indexOf('bet'), part('beta') === part('better'));
let last; for (const n of names) { last = n.toUpperCase(); gc2() } function gc2() { const l = []; for (let i = 0; i < 1000; i++) l.push([i]); return l.length }
console.log(last, last === 'GAMMA');
