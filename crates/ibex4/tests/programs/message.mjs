// An error's message is its own only if it was given one, and its name only if the program sets it.
const e = new Error(); console.log(Object.hasOwn(e, 'message'), 'message' in e, e.message === '', e.name);
const f = new Error('x'); console.log(Object.hasOwn(f, 'message'), 'message' in f, f.message); delete f.message; console.log(Object.hasOwn(f, 'message'), 'message' in f, f.message === '', String(f));
class G extends Error {} const g = new G('y'); delete g.message; console.log(g.message === '', String(g)); const h = new G(); console.log(Object.hasOwn(h, 'message'), h.message === '', JSON.stringify(h));
class I extends Error { constructor() { super(); this.message = 'own'; } } console.log(Object.keys(new I()), new I().message, JSON.stringify(new I()), String(new I()));
class J extends Error { message = 'field'; } console.log(Object.keys(new J('k')), new J('k').message, Object.keys(new J()));
const k = { ...new Error('z') }; console.log(k, Object.keys(k)); const l = Object.assign({}, new G('w')); console.log(l);
