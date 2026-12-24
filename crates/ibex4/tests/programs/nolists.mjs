// Without an iterator of the program's own anywhere, only built-in lists can be gone through.
const from = (x) => { try { return JSON.stringify(Array.from(x)); } catch (e) { return e.name; } };
console.log([{}, { length: 2 }, { length: 2, 0: 'a' }, [1, , 3], 'ab', new Set([1]), 5, () => 1, null].map(from).join(' '), Array.from({ a: 1 }).length);
