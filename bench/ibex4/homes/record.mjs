// Wraps the object of every `obj.name` as __m(obj,"name",isWrite).name and prepends a recorder. Usage: node record.mjs in.mjs out.mjs rounds; needs acorn.mjs beside it
import {parse} from './acorn.mjs'; import fs from 'node:fs';
const [,,inp,out,rounds]=process.argv; let src=fs.readFileSync(inp,'utf8'); const ast=parse(src,{ecmaVersion:'latest',sourceType:'module',preserveParens:true,allowHashBang:true});
const ins=[]; let n=0;
(function go(node,parent,key,ctx){ if(!node||typeof node.type!=='string') return;
  if(node.type==='ChainExpression') ctx={...ctx,chain:true};
  const isNewCallee=parent&&parent.type==='NewExpression'&&key==='callee'; if(isNewCallee) ctx={...ctx,nw:true}; else if(ctx.nw&&(key==='arguments'||node.type==='ParenthesizedExpression'||node.type.includes('Function'))) ctx={...ctx,nw:false};
  if(node.type==='MemberExpression'&&!node.computed&&node.property.type==='Identifier'&&node.object.type!=='Super'&&!ctx.nw&&!(ctx.chain&&(node.object.type==='MemberExpression'||node.object.type==='CallExpression'))){
    const w=(parent.type==='AssignmentExpression'&&key==='left')||parent.type==='UpdateExpression'||(parent.type==='UnaryExpression'&&parent.operator==='delete'); ins.push([node.object.start,'__m(',0,-node.object.end],[node.object.end,`,${JSON.stringify(node.property.name)}${w?',1':''})`,1,-node.object.start]); n++; }
  for(const k in node){ const v=node[k]; if(k==='type'||k==='start'||k==='end') continue; if(Array.isArray(v)) v.forEach(c=>go(c,node,k,ctx)); else if(v&&typeof v.type==='string') go(v,node,k,ctx); }
})(ast,null,null,{chain:false,nw:false});
ins.sort((a,b)=>a[0]-b[0]||b[2]-a[2]||a[3]-b[3]); let o='',p=0; for(const [at,t] of ins){ o+=src.slice(p,at)+t; p=at; } o+=src.slice(p);
const loop=/for\s*\(let __i\s*=\s*0;\s*__i\s*<\s*30;\s*__i\+\+\)/; o=o.replace(loop,`for (let __i=0; __i<${rounds}; __i++)`);
const rec=`const __S=new Map(),__O=new WeakMap(),__W=new Map(),__own=Reflect.ownKeys,__has=Object.prototype.hasOwnProperty,__gp=Object.getPrototypeOf,__OP=Object.prototype; const __N=()=>Object.create(null),__PR=new Map(); let __k=0,__tot=0,__prim=0,__bi=0; const __B=new Set([Array,Map,Set,WeakMap,WeakSet,RegExp,Date,Promise,Error,ArrayBuffer,DataView,Function,URL,Headers,Request,Response,ReadableStream,TextEncoder,TextDecoder,AbortController].map(c=>c.prototype).concat([__gp(Uint8Array.prototype)]));
function __bt(o){ for(let q=__gp(o),i=0;q&&q!==__OP&&i<8;q=__gp(q),i++) if(__B.has(q)) return true; return false; }
function __m(o,n,w){ __tot++; if(o===null||typeof o!=='object'){ __prim++; return o; } if(++__k%SAMPLE) return o; if(Array.isArray(o)||__bt(o)||o===globalThis||o===Math||o===JSON||o===Object||o===console){ __bi++; return o; }
 let ks; try{ ks=__own(o).filter(k=>typeof k==='string'); }catch{ return o; } const sig=ks.length>64?'#dict':ks.slice().sort().join('\\u0001'); let s=__S.get(sig); if(!s) __S.set(sig,s={keys:ks.length>64?null:ks,objs:0,r:__N(),w:__N(),absent:__N(),proto:__N()}); const old=__O.get(o); if(old!==s){ if(old) old.objs--; s.objs++; __O.set(o,s); }
 if(w){ s.w[n]=(s.w[n]||0)+1; } else if(__has.call(o,n)){ s.r[n]=(s.r[n]||0)+1; const d=Object.getOwnPropertyDescriptor(o,n),v=d.value; const t=typeof v==='number'?((v|0)===v&&!Object.is(v,-0)?1:2):4; __W.set(n,(__W.get(n)||0)|t); } else if(n in o){ s.proto[n]=(s.proto[n]||0)+1; const p=__gp(o); let e=__PR.get(p); if(!e) __PR.set(p,e=__N()); e[n]=(e[n]||0)+1; } else s.absent[n]=(s.absent[n]||0)+1; return o; }
`.replace('SAMPLE',process.env.SAMPLE||'1');
const hb=o.startsWith('#!')?o.indexOf('\n')+1:0; o=o.slice(0,hb)+rec+o.slice(hb)+`\n;(await import('node:fs')).writeFileSync(process.env.OUT,JSON.stringify({tot:__tot,prim:__prim,bi:__bi,sampled:__k,shapes:[...__S.values()],widths:[...__W],chains:[...__PR].map(([p,r])=>{ const names=[]; for(let q=p;q&&q!==__OP;q=__gp(q)) for(const k of __own(q)) if(typeof k==='string'&&k!=='constructor'&&!names.includes(k)) names.push(k); return {names,r}; })}));`;
fs.writeFileSync(out,o); console.log(inp.split('/').pop(),n,'sites');
