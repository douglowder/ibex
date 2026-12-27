// Errors whose class says what they are called.
class MyError extends Error { }
MyError.prototype.name = 'MyError';
class Sub extends MyError { constructor(m, code) { super(m); this.code = code } }
class Named extends TypeError { }
Object.defineProperty(Named.prototype, 'name', { value: 'Named' });
class Told extends Error { }
Told.prototype.message = 'nothing said';
const all = [new MyError('one'), new Sub('two', 2), new Named('three'), new Told(), new Told('five'), new Error('six'), new RangeError()];
for (const e of all) console.log(String(e), '|', e.name, '|', e.message, '|', e.hasOwnProperty('name'), e.hasOwnProperty('message'), 'name' in e, e instanceof MyError, Object.keys(e).join());
all[0].name = 'Own'; console.log(String(all[0]), all[0].hasOwnProperty('name'), String(all[1]));
delete all[0].name; console.log(String(all[0]));
delete all[4].message; console.log(String(all[4]));
MyError.prototype.name = 'Renamed'; console.log(String(all[1]));
delete MyError.prototype.name; console.log(String(all[1]), String(new Sub('x', 1)));
for (const e of all) try { throw e } catch (x) { console.log(x === e, x.constructor === e.constructor, JSON.stringify(x)) }
