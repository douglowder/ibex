// The method is read before the arguments are evaluated.
const make = (k) => k === 0 ? "a text" : k === 1 ? { slice: (n) => "old " + n, every: (f) => "old " + f(1) } : k === 2 ? [4, 5, 6] : { get slice() { log.push("read"); return (n) => "got " + n; } };
const log = [];
const out = [];
for (const k of [0, 1, 2, 3]) {
  const x = make(k);
  const arg = (n) => { log.push("argument " + k); if (k === 1) x.slice = (m) => "new " + m; return n; };
  out.push(String(x.slice(arg(2))));
}
for (const k of [1, 2]) {
  const x = make(k);
  out.push(String(x.every((k === 1 && (x.every = () => "new"), (y) => y > 0))));
}
try { make(5).slice(log.push("never?")); } catch (e) { out.push(e.name); }
const none = (k) => k ? undefined : "t";
try { none(1).slice(log.push("not before the error")); } catch (e) { out.push(e.name); }
console.log(out.join("; "));
console.log(log.join("; "));
