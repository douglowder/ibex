import {Marked} from 'PKGS/marked/package/lib/marked.esm.js'; import fs from 'node:fs'; const md=['zod','three','marked','luxon','js-yaml'].map(p=>fs.readFileSync('PKGS/'+p+'/package/README.md','utf8')).join('\n\n');
async function benchRun(){ const m=new Marked(); let n=0; for(let i=0;i<4;i++) n+=m.parse(md).length; return n; }
const __checks=[]; for (let __i=0; __i<30; __i++) { __checks.push(await benchRun(__i)); } console.log(JSON.stringify([__checks,[]]));
