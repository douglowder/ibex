// Kinds of errors, whatever they are called.
class MyError extends TypeError { constructor(m) { super(m); this.name = "MyError"; } }
class Plain extends Error { constructor(m, code) { super(m); this.code = code; } }
const make = (k) => k === 0 ? new MyError("a") : k === 1 ? new Plain("b", 7) : k === 2 ? new RangeError("c") : k === 3 ? new TypeError("d") : new Error("e");
for (let k = 0; k < 5; k++) {
  const e = make(k);
  console.log(k, e.name, e.message, e instanceof TypeError, e instanceof RangeError, e instanceof Error, e instanceof MyError, e instanceof Plain);
}
const t = new TypeError("renamed");
t.name = "Other";
console.log(t instanceof TypeError, t instanceof RangeError, String(t));
const r = new Error("fake");
r.name = "TypeError";
console.log(r instanceof TypeError, r instanceof Error, String(r));
function any(k) { try { if (k === 0) null.x; if (k === 1) [].length = -1; if (k === 2) throw new MyError("z"); if (k === 3) undefinedName; } catch (e) { return e; } return new Error("none"); }
for (let k = 0; k < 4; k++) { const e = any(k); console.log(k, e.name, e instanceof TypeError, e instanceof RangeError, e instanceof Error); }
const e = new SyntaxError("s");
console.log(e instanceof SyntaxError, e instanceof Error, e.name, String(e));
console.log(new ReferenceError("r").name, new EvalError("r").name, new URIError("r").name);
try { undefinedThing; } catch (x) { console.log(x instanceof ReferenceError, x.name, x.message); }
try { JSON.parse("{"); } catch (x) { console.log(x instanceof SyntaxError, x instanceof TypeError, x.name); }
class Parse extends SyntaxError { constructor(m, at) { super(m); this.at = at; } }
const p = new Parse("bad", 3);
console.log(p instanceof SyntaxError, p instanceof Parse, p.name, p.at, String(p));
console.log(typeof SyntaxError, typeof ReferenceError);
