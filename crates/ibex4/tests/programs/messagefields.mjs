// An error whose class gives it a message or a stack of its own, before or after other properties.
class Q extends Error { a = 1; message = 'q'; b = 2; constructor(x) { super(x); } } for (const q of [new Q('g'), new Q()]) console.log(Object.keys(q), JSON.stringify(q));
class R extends Error { a = 1; message = 'r'; b = 2; } for (const q of [new R('g'), new R()]) console.log(Object.keys(q), JSON.stringify(q));
class S extends Error { constructor(m) { super(m); this.a = 1; this.message = 's' + m; this.b = 2; } } for (const q of [new S('g'), new S()]) console.log(Object.keys(q), JSON.stringify(q));
class T extends Error { constructor() { super(); this.a = 1; this.message = 't'; this.b = 2; } } console.log(Object.keys(new T()), JSON.stringify(new T()));
class U extends Error { constructor() { super('u'); this.a = 1; this.message = 't'; this.name = 'U'; this.b = 2; } } console.log(Object.keys(new U()), JSON.stringify(new U()));
class V extends Error { stack = 'none'; z = 1; } console.log(Object.keys(new V('v')), new V().stack);
class C0 extends Error { q0 = 'yy'; constructor() { super('text'); this.message = 'zz'; } } class C1 extends C0 { message; constructor(x) { super(); this.message = x; this.last = 1; } } console.log(JSON.stringify(new C1(0)), JSON.stringify(new C0()));
class W extends RangeError { p0 = 1; constructor(m) { super(m); this.message = 'w'; this.p1 = 2; } } for (const m of ['given', undefined]) { const w = new W(m); console.log(Object.keys(w)); Object.defineProperty(w, 'message', { value: 'yy', enumerable: true }); console.log(Object.keys(w), { ...w }); }
