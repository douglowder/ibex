let seed = 99; function lcg() { seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff; return seed; }
const N = 96, A = new Float64Array(N * N), B = new Float64Array(N * N), C = new Float64Array(N * N);
for (let i = 0; i < N * N; i++) { A[i] = ((lcg() >> 4) % 1000) / 8; B[i] = ((lcg() >> 4) % 1000) / 16; }
function mul(turn) { A[turn & 1023] += 1; for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) { let s = 0; for (let k = 0; k < N; k++) s += A[i * N + k] * B[k * N + j]; C[i * N + j] = s; } }
const t = []; for (let r = 0; r < 60; r++) { const a = performance.now(); for (let z = 0; z < 4; z++) mul(r * 4 + z); t.push(performance.now() - a); }
const w = t.slice(10).sort((a, b) => a - b); console.log('Bun AOT matmul', (w[25] * 1e6 / (N * N * N * 4)).toFixed(4), 'ns per multiply-add', C[5]);
