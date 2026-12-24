// Prints a program that walks a small tree with `kinds` node types, plus one added line that runs once,
// outside the walk. Usage: node walk.mjs kinds [line]. Each program prints [ns per node, checksum].
const LINES = {
  clean: "",
  "Object.assign": "{const o=mk(0);Object.assign(o,{start:1});globalThis.__q=o.start;}",
  delete: "{const o=mk(0);delete o.end;globalThis.__q=o.start;}",
  defineProperty: "{const o=mk(0);Object.defineProperty(o,'start',{value:3});globalThis.__q=o.start;}",
  "JSON.parse": "globalThis.__q=w(JSON.parse(JSON.stringify(mk(1))));",
  structuredClone: "globalThis.__q=w(structuredClone(mk(1)));",
  "console.log": "if(rnd()===-1)console.log(TREE);",
  "computed-write": "{const kk=['start','end'][rnd()&1];TREE[kk]=TREE[kk]|0;}",
};
const [kinds = "list", line = "clean"] = process.argv.slice(2);
if (kinds === "list") {
  console.log(Object.keys(LINES).join("\n"));
  process.exit();
}
const each = (f) => Array.from({ length: +kinds }, (_, i) => f(i)).join("\n");
const extra = (i) => Array.from({ length: i % 4 }, (_, j) => `,m${i}_${j}:${j}`).join("");
console.log(`const now=typeof __ibex_now_ms==='function'?__ibex_now_ms:()=>performance.now();
let seed=99;function rnd(){seed=(seed*1103515245+12345)&0x7fffffff;return seed>>8;}
function mk(d){const p=rnd()%100000;if(d===0)return{type:'Leaf',start:p,end:p+3};switch(p%${kinds}){
${each((i) => `case ${i}:return{type:'Kind${i}',start:p,end:p+${i + 2}${extra(i)},a${i}:mk(d-1),b${i}:mk(d-1)};`)}
}}const TREE=mk(10);
function w(n){const s=n.end-n.start;switch(n.type){case 'Leaf':return s;
${each((i) => `case 'Kind${i}':return s+w(n.a${i})+w(n.b${i});`)}
}return 0;}
${LINES[line]}
const t=[];let c=0;for(let r=0;r<120;r++){const a=now();c=0;for(let i=0;i<50;i++)c+=w(TREE);t.push(now()-a);}
const z=t.slice(40).sort((a,b)=>a-b);console.log(JSON.stringify([z[z.length>>1]*1e6/(50*2047),String(c)]));`);
