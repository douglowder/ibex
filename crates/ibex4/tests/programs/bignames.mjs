// Names that are whole numbers come first, in order, up to 2^32 - 2.
const show = (...a) => console.log(...a);
const big = [5, 2147483647, 2147483648, 3221225472, 4294967294, 4294967295, 4294967296, 2 ** 53, 1e21, 0, 1.5, -1];
const fill = (o, list) => { o.b = 'b'; for (const k of list) o[k] = k; o.a = 'a'; return o; };
const o1 = fill({}, big), o2 = fill({ z: 1 }, [...big].reverse()), o3 = fill({}, big.map(String));
for (const o of [o1, o2, o3]) { show(Object.keys(o).join()); show(Object.values(o).join()); show(Object.entries(o).join('|')); const n = []; for (const k in o) n.push(k); show(n.join()); show(JSON.stringify(o)); show({ ...o }); show(o); delete o[2147483648]; o[2147483648] = 'again'; show(Object.keys(o).join()); }
const lit = { 4294967295: 1, 4294967294: 2, x: 3, 2147483648: 4, 7: 5 }; show(Object.keys(lit), lit, JSON.stringify(lit));
const count = {}; for (let i = 0; i < 40; i++) count[(i * 2 ** 30) % (2 ** 32 + 7)] = i; show(Object.keys(count).join(), Object.keys(count).length);
const many = {}; for (let i = 0; i < 200; i++) many[i % 3 ? 'k' + i : 4294967294 - i * 7] = i; show(Object.keys(many).slice(0, 12).join(), Object.keys(many).slice(-3).join());
const copy = Object.assign({ q: 1 }, o1); show(Object.keys(copy).join()); const { 5: five, ...rest } = o1; show(five, Object.keys(rest).join());
show(Object.fromEntries(big.map((k) => [k, 1])), structuredClone(o1), JSON.parse('{"b":1,"4294967294":2,"4294967295":3,"9":4,"2147483648":5}'));
class C { constructor() { this.m = 1; this[4294967290] = 2; this[3] = 3; } } show(new C(), Object.keys(new C()));
const g = Object.fromEntries([1, 2, 3].map((x) => [x * 1500000000, x])); show(Object.keys(g)); show('2147483648' in o1, 2147483648 in o1, o1[2147483648], o1['2147483648'], Object.hasOwn(o1, 4294967294));
