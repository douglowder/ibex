import ts from 'PKGS/ts5/package/lib/typescript.js'; import fs from 'node:fs';
const lib=fs.readFileSync('PKGS/ts5/package/lib/lib.es5.d.ts','utf8');
const src=`interface Shape<K extends string>{ kind:K; id:number } type Circle=Shape<'circle'>&{r:number}; type Sq=Shape<'sq'>&{s:number}; type Any2=Circle|Sq;
class Store<T extends {id:number}>{ private m:{[k:string]:T}={}; add(t:T){ this.m[String(t.id)]=t; return this } map<U>(f:(t:T)=>U):U[]{ return Object.keys(this.m).map(k=>f(this.m[k])) } }
function area(a:Any2):number{ switch(a.kind){ case 'circle': return Math.PI*a.r**2; case 'sq': return a.s*a.s } }
const st=new Store<Any2>().add({kind:'circle',id:1,r:2}).add({kind:'sq',id:2,s:3}); const xs:number[]=st.map(area); const bad:string=xs[0];
type Deep<T>={readonly [K in keyof T]:T[K] extends object?Deep<T[K]>:T[K]}; const d:Deep<{a:{b:number}}>={a:{b:1}}; d.a.b=2; function pick<T,K extends keyof T>(o:T,...ks:K[]):Pick<T,K>{ const r={} as Pick<T,K>; ks.forEach(k=>{r[k]=o[k]}); return r } pick({x:1,y:'a'},'x').y;`;
async function benchRun(){ const files={'a.ts':src,'lib.d.ts':lib}; const host={getSourceFile:(f,v)=>files[f]===undefined?undefined:ts.createSourceFile(f,files[f],v,true),getDefaultLibFileName:()=>'lib.d.ts',writeFile(){},getCurrentDirectory:()=>'',getCanonicalFileName:f=>f,useCaseSensitiveFileNames:()=>true,getNewLine:()=>'\n',fileExists:f=>f in files,readFile:f=>files[f]};
 const p=ts.createProgram(['a.ts'],{strict:true,target:ts.ScriptTarget.ES2020},host); let out=''; p.emit(undefined,(n,t)=>{out+=t}); return ts.getPreEmitDiagnostics(p).map(d=>d.code+':'+d.start).join()+'|'+out.length; }
const __checks=[]; for (let __i=0; __i<30; __i++) { __checks.push(await benchRun(__i)); } console.log(JSON.stringify([__checks,[]]));
