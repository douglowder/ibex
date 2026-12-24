import fs from 'node:fs'; import {analyze} from './static.mjs';
// Usage: node assign.mjs program.mjs recorded.json. LAM weighs object size against reads that miss their home.
const src=process.argv[2], rec=process.argv[3], app=src.split('/').pop().replace(/\.mjs$/,''), LAM=+(process.env.LAM||2), WIDE=process.env.WIDE==='1', CAP=+(process.env.CAP||4), VERB=process.env.VERB;
const d=JSON.parse(fs.readFileSync(rec,'utf8')), st=analyze(fs.readFileSync(src,'utf8'));
const mask=new Map(d.widths), width=n=>{ if(WIDE) return 2; const m=mask.get(n)||4; return (m&2)||((m&1)&&(m&4))?2:1; };
// groups:[{names,objs,rd(n)}]. Greedy placement by weight, then three improvement sweeps. Cost = displaced reads + LAM * words of growth.
function place(groups,weak,weight,W,MAX){ const home=new Map(),of=new Map(),wk=new Map(); for(const g of groups){ g.occ=new Array(MAX+2).fill(0); g.pack=g.names.reduce((a,n)=>a+W(n),0); for(const n of g.names){ let l=of.get(n); if(!l) of.set(n,l=[]); l.push(g); } }
  for(const u of weak){ const g={occ:new Array(MAX+2).fill(0)}; for(const n of u){ let l=wk.get(n); if(!l) wk.set(n,l=[]); l.push(g); } }
  const names=[...new Set([...of.keys(),...wk.keys(),...weight.keys()])].sort((a,b)=>((weight.get(b)||0)-(weight.get(a)||0))||((of.get(b)?.length||0)-(of.get(a)?.length||0))||(a<b?-1:1));
  const put=(n,o,s)=>{ const w=W(n); for(const g of of.get(n)||[]) for(let i=0;i<w;i++) g.occ[o+i]+=s; for(const g of wk.get(n)||[]) for(let i=0;i<w;i++) g.occ[o+i]+=s; };
  for(let sweep=0;sweep<4;sweep++) for(const n of names){ const w=W(n),gs=of.get(n)||[],ws=wk.get(n)||[],wt=weight.get(n)||0; if(home.has(n)) put(n,home.get(n),-1); let best=0,bc=Infinity; for(const g of gs){ g.ext=0; for(let i=MAX-1;i>=0;i--) if(g.occ[i]){ g.ext=i+1; break; } }
    for(let o=0;o+w<=MAX;o+=w){ let c=0.001*o; for(const g of gs){ if(g.occ[o]||(w===2&&g.occ[o+1])||o+w>g.pack+CAP) c+=((g.rd?g.rd(n):wt)+0.5)*(g.k||1); c+=LAM*g.objs*Math.max(0,o+w-Math.max(g.ext,sweep?g.pack:0)); if(c>=bc) break; } if(c<bc) for(const g of ws) if(g.occ[o]||(w===2&&g.occ[o+1])) c+=0.3*Math.min(wt,20)+0.1; if(c<bc){ bc=c; best=o; } }
    home.set(n,best); put(n,best,1); }
  return home; }
// Score an assignment on the objects the program really made. Names claim homes in creation order; a loser is displaced. SLACK = most wasted words allowed per object.
const ids=new Map(),bit=n=>{ if(!ids.has(n)) ids.set(n,ids.size); return ids.get(n)%32; }, miss=new Map();
function score(home,SLACK){ let hit=0,own=0,ab=0,abHit=0,bytes=0,packed=0,wr=0,wrHit=0; for(const s of d.shapes){ const R=Object.values(s.r).reduce((a,b)=>a+b,0),A=Object.values(s.absent).reduce((a,b)=>a+b,0),Wr=Object.values(s.w).reduce((a,b)=>a+b,0); own+=R; ab+=A; if(!s.keys) continue; for(const n in s.w) if(s.keys.includes(n)) wr+=s.w[n];
    const occ=[]; let at=[],out=[]; for(const n of s.keys){ const o=home.get(n),w=width(n); if(o===undefined||occ[o]||(w===2&&occ[o+1])){ out.push(n); continue; } for(let i=0;i<w;i++) occ[o+i]=1; at.push([n,o,w]); }
    const pw=s.keys.reduce((a,n)=>a+width(n),0); at.sort((a,b)=>a[1]-b[1]); const size=()=>{ const used=at.reduce((a,x)=>a+x[2],0),ext=at.length?at[at.length-1][1]+at[at.length-1][2]:0,ow=out.reduce((a,n)=>a+width(n),0); return Math.max(ext,used+ow); };
    while(at.length&&size()-pw>SLACK){ out.push(at.pop()[0]); }
    const H=new Set(at.map(x=>x[0])); for(const n in s.r) if(H.has(n)) hit+=s.r[n]; for(const n in s.w) if(H.has(n)) wrHit+=s.w[n]; { const bits=new Set(out.map(bit)); for(const n in s.absent) if(!bits.has(bit(n))) abHit+=s.absent[n]; } if(VERB&&SLACK===4) for(const n in s.r) if(!H.has(n)) miss.set(n,(miss.get(n)||0)+s.r[n]); const k=Math.max(0,s.objs),r8=x=>8+Math.ceil(x/2)*8; bytes+=k*r8(size()); packed+=k*r8(pw); }
  return {own:100*hit/own,ab:ab?100*abHit/ab:null,wr:100*wrHit/wr,grow:100*(bytes/packed-1),n:own}; }
const stat=place(st.groups.map(names=>({names,objs:1})),st.weak,st.sites,width,96);
const tot=new Map(); for(const s of d.shapes) for(const n in s.r) tot.set(n,(tot.get(n)||0)+s.r[n]);
const orc=place(d.shapes.filter(s=>s.keys).map(s=>({names:s.keys,objs:Math.max(0,s.objs),rd:n=>s.r[n]||0})),[],tot,width,96);
const M1=()=>1, sm=(home)=>{ let h=0,t=0,o=0; for(const c of d.chains){ const used=new Map(); for(const n of c.names){ const p=home.get(n); if(p!==undefined&&!used.has(p)) used.set(p,n); } for(const n in c.r){ if(!c.names.includes(n)){ o+=c.r[n]; continue; } t+=c.r[n]; if(used.get(home.get(n))===n) h+=c.r[n]; } } return {pct:t?100*h/t:null,t,o}; };
const ms=sm(place(st.methods.map(names=>({names,objs:0.01})),[],st.sites,M1,1024)); const nogroup=[...tot.keys()].filter(n=>!st.groups.some(g=>g.includes(n))).length;
const f=x=>x===null?'    –':x.toFixed(1).padStart(5); const row=[app.padEnd(27),String(tot.size).padStart(4),String(st.groups.length).padStart(5)]; const res={app}; for(const [nm,h] of [['static',stat],['oracle',orc]]) for(const sl of [1e9,4,2]){ const r=score(h,sl); res[nm+(sl>99?'':sl)]=r; row.push(`${f(r.own)}/${f(r.grow)}`); }
row.push('abs',f(res.static4.ab),'wr',f(res.static4.wr),'meth',f(ms.pct)); res.meth=ms;  console.log(row.join(' ')); if(VERB){ const r=score(stat,4); console.log([...miss].sort((a,b)=>b[1]-a[1]).slice(0,14).map(([n,c])=>`${n}@${stat.get(n)}:${(100*c/r.n/2).toFixed(1)}%`).join(' ')); }
