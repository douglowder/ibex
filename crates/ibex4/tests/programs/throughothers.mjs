// Objects that are filled in step by step, and seen through each other in between.
let count = 0; const h = () => { count++; if (count > 1000) console.log('many'); return count; };
function both(k) { const o = {}, p = {}; o.a = p; h(); const x = o.a; x.b = k; p.d = 3; o.c = 2; return JSON.stringify([o, p, x]); }
function three(k) { const o = {}, p = {}, q = {}; o.a = p; p.q = q; h(); const x = o.a, y = x.q; y.z = k; x.b = y.z + 1; q.e = h() - h(); p.d = x.b; o.c = p.d; return JSON.stringify([o, p, q]); }
function inside(k) { const o = {}; o.a = {}; o.a.b = {}; h(); const x = o.a.b; x.c = k; o.a.d = x.c * 2; o.e = o.a.d; x.f = o; return Object.keys(x).join() + JSON.stringify(o.a.d) + (x.f === o); }
for (let k = 0; k < 3; k++) console.log(both(k), three(k), inside(k));
