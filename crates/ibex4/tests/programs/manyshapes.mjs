// Copies that remember how the last one was made: a thousand shapes of objects take turns.
const make = (i) => {
  const o = { id: i }; if (i & 1) o.a = i; if (i & 2) o.b = 'b' + i; if (i & 4) o.c = i / 2; if (i & 8) o.d = -i; if (i & 16) o.e = [i];
  if (i & 32) o.f = i + 1; if (i & 64) o.g = 'g'; if (i & 128) o.h = null; if (i & 256) o.i = i * 2; if (i & 512) o.j = i === 512; return o;
};
const all = Array.from({ length: 1024 }, (_, i) => make(i)), text = (o) => JSON.stringify(o), bad = [0, 0, 0, 0];
for (let r = 0; r < 2; r++) for (const o of all) { const c = { ...o }; if (Object.keys(c).join() !== Object.keys(o).join() || text(c) !== text(o)) bad[0]++; }
for (let r = 0; r < 2; r++) for (const o of all) { const { id, ...c } = o; if (text({ id, ...c }) !== text(o) || 'id' in c) bad[1]++; }
for (let r = 0; r < 2; r++) for (const o of all) { const c = Object.assign({ z: 1 }, o); if (text(c) !== '{"z":1,' + text(o).slice(1)) bad[2]++; }
for (let r = 0; r < 2; r++) for (let i = 0; i < 1024; i++) { const c = { ...all[i], ...all[1023 - i] }; if (Object.keys(c).length !== 11 || c.id !== 1023 - i) bad[3]++; }
console.log(bad.join());
