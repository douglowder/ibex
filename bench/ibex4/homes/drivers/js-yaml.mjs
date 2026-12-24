import * as Y from 'PKGS/js-yaml/package/dist/js-yaml.mjs'; const L=Y.load||Y.default.load,D=Y.dump||Y.default.dump;
async function benchRun(){ const o={list:Array.from({length:300},(_,i)=>({id:i,name:'item '+i,on:i%2===0,w:i/4,tags:['x','y: z','- q'],nested:{a:{b:[1,2,{c:null}]},t:'multi\nline '+i}}))}; const t=D(o); const b=L(t); return t.length+':'+b.list.length+':'+JSON.stringify(b).length; }
const __checks=[]; for (let __i=0; __i<30; __i++) { __checks.push(await benchRun(__i)); } console.log(JSON.stringify([__checks,[]]));
