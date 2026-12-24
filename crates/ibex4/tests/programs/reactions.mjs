// Reactions of promises hold what nothing else does.
const gates = [], wait = () => new Promise((r) => gates.push(r)); let sum = 0;
for (let i = 0; i < 60; i++) { const own = { i, text: 'n' + i }; wait().then((x) => { sum += own.i + x + own.text.length; }, () => { sum += own.i; }); }
const junk = []; for (let i = 0; i < 3000; i++) junk[i % 8] = new Array(900).fill(i + 0.5);
gates.forEach((g, i) => g(i)); await null; await null; console.log(sum, junk.length);
