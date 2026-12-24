// Copies of copies of objects whose names only the runtime knows.
const all = []; for (let i = 0; i < 3; i++) all.push({ ...JSON.parse('{"c":8,"message":"t"}') });
console.log(all.map((o) => ({ ...o })).map((o) => Object.keys(o).length));
const keys = ["x", "y"]; const by = {}; for (const k of keys) by[k] = k + 1; const twice = [by, {}].map((o) => ({ ...o })).map((o) => ({ ...o })); console.log(twice, twice.map((o) => o.x)); const { ...rest } = twice[0]; console.log(rest, { ...rest }.y);
class E extends Error { constructor(x) { super(); this.name = x; } } const e = new E("own"); console.log(e.name); for (const k of ["name", "z"]) delete e[k]; console.log(e.name, Object.keys(e)); class G extends Error {} const g = new G("m"); delete g.message; console.log(g.message === "", Object.keys(g));
