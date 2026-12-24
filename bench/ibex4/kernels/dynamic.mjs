const now = typeof __ibex_now_ms === 'function' ? __ibex_now_ms : () => performance.now();
let seed = 777; function rnd() { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed; }
const K = {};
// small string-tagged tree that fits in cache: separates dispatch cost from cache misses
const T = ['Program','Block','If','Call','Member','Ident','Num','Str','Binary','Return'];
function mk(d){ const p=rnd()%1000; if(d===0) return p%2?{type:'Ident',start:p,name:'v'+(p%50)}:{type:'Num',start:p,value:p/8}; switch(p%5){case 0:return{type:'Block',start:p,body:[mk(d-1),mk(d-1),mk(d-1)]};case 1:return{type:'If',start:p,test:mk(d-1),consequent:mk(d-1)};case 2:return{type:'Call',start:p,callee:mk(d-1),args:[mk(d-1),mk(d-1)]};case 3:return{type:'Binary',start:p,op:'+',left:mk(d-1),right:mk(d-1)};default:return{type:'Return',start:p,arg:mk(d-1)};} }
const SMALLAST = mk(8); let NODES=0;
function w(n){ NODES++; const s=n.start; switch(n.type){case 'Block':{let t=s;for(let i=0;i<n.body.length;i++)t+=w(n.body[i]);return t;}case 'If':return s+w(n.test)+w(n.consequent);case 'Call':{let t=s+w(n.callee);for(let i=0;i<n.args.length;i++)t+=w(n.args[i]);return t;}case 'Binary':return s+w(n.left)+w(n.right);case 'Return':return s+w(n.arg);case 'Ident':return s+n.name.length;case 'Num':return s+n.value;}return s; }
K.astsmall=[()=>{let s=0;for(let i=0;i<60;i++)s+=w(SMALLAST);return s;}];
// generic visitor: computed keys over unknown node shapes (Prettier, ESLint, Babel style)
const VK={Block:['body'],If:['test','consequent'],Call:['callee','args'],Binary:['left','right'],Return:['arg'],Ident:[],Num:[]};
function visit(n,f){ f(n); const ks=VK[n.type]; for(let i=0;i<ks.length;i++){ const c=n[ks[i]]; if(Array.isArray(c)) for(let j=0;j<c.length;j++) visit(c[j],f); else visit(c,f);} }
K.visitor=[()=>{let c=0;for(let i=0;i<40;i++)visit(SMALLAST,n=>{c+=n.start&3;});return c;}];
// handler table dispatch
const H={Block(n){let t=1;for(const c of n.body)t+=h(c);return t;},If(n){return h(n.test)+h(n.consequent);},Call(n){let t=h(n.callee);for(const c of n.args)t+=h(c);return t;},Binary(n){return h(n.left)+h(n.right);},Return(n){return h(n.arg);},Ident(){return 1;},Num(){return 2;}};
function h(n){return H[n.type](n);} K.handlers=[()=>{let s=0;for(let i=0;i<60;i++)s+=h(SMALLAST);return s;}];
// dictionary counting with dynamic string keys
const WS=[];for(let i=0;i<4000;i++)WS.push('k'+(rnd()%700)); K.dict=[()=>{let t=0;for(let r=0;r<20;r++){const d={};for(let i=0;i<WS.length;i++){const k=WS[i];d[k]=(d[k]||0)+1;}for(const k in d)t+=d[k];}return t;}];
// Map with object values, string keys
K.mapobj=[()=>{let t=0;for(let r=0;r<20;r++){const m=new Map();for(let i=0;i<WS.length;i++){const k=WS[i];let e=m.get(k);if(!e){e={n:0,last:0};m.set(k,e);}e.n++;e.last=i;}for(const e of m.values())t+=e.n*e.last;}return t;}];
// immutable update: spread and destructuring with rest
K.spread=[()=>{let st={a:1,b:2,c:3,d:{x:1,y:2},e:[1,2,3]};for(let i=0;i<60000;i++){st={...st,a:st.a+1,d:{...st.d,x:i&7}};}const {a,...rest}=st;return a+rest.d.x+rest.e.length;}];
// string building and escaping (SSR, printers)
const ESC=/[&<>"]/;function esc(s){if(!ESC.test(s))return s;let o='';for(let i=0;i<s.length;i++){const c=s.charCodeAt(i);o+=c===38?'&amp;':c===60?'&lt;':c===62?'&gt;':c===34?'&quot;':s[i];}return o;}
const TX=[];for(let i=0;i<200;i++)TX.push(i%6?'plain text '+i:'a<b & "c'+i+'"');
K.html=[()=>{let n=0;for(let r=0;r<40;r++){let o='';for(let i=0;i<TX.length;i++)o+='<li class="'+(i&1?'odd':'even')+'">'+esc(TX[i])+'</li>';n+=o.length;}return n;}];
// sort with comparator, array methods on records
const RECS=[];for(let i=0;i<2000;i++)RECS.push({id:i,score:rnd()%5000,name:'n'+(rnd()%900)});
K.sort=[()=>{let t=0;for(let r=0;r<6;r++){const a=RECS.slice().sort((p,q)=>p.score-q.score||(p.name<q.name?-1:1));t+=a[10].id+a[1000].id;}return t;}];
// iterators, generators, destructuring
function* gen(n){for(let i=0;i<n;i++)yield [i,i*2];} K.gen=[()=>{let s=0;for(let r=0;r<30;r++)for(const [a,b] of gen(2000))s+=a^b;return s;}];
// closures stored in objects, event-emitter style
class Em{constructor(){this.m=new Map();}on(e,f){let l=this.m.get(e);if(!l)this.m.set(e,l=[]);l.push(f);return this;}emit(e,...a){const l=this.m.get(e);if(l)for(const f of l)f(...a);}}
K.emitter=[()=>{const e=new Em();let s=0;e.on('a',(x,y)=>{s+=x+y;}).on('a',x=>{s^=x;}).on('b',()=>{s++;});for(let i=0;i<60000;i++)e.emit(i&3?'a':'b',i,1);return s;}];
// try/catch, optional chaining, defaults, rest args
function opt(o,...r){const {p={},q=3}=o??{};return (p?.v??q)+r.length;} K.optional=[()=>{let s=0;const I=[{p:{v:1}},null,{q:9},{p:{}}];for(let i=0;i<200000;i++){try{s+=opt(I[i&3],i);}catch{s--;}}return s;}];
// class hierarchy, super, getters, instanceof
class No{constructor(t){this.t=t;}get kind(){return this.t;}size(){return 1;}}class Le extends No{constructor(v){super('leaf');this.v=v;}size(){return super.size()+this.v;}}class Br extends No{constructor(c){super('branch');this.c=c;}size(){let s=super.size();for(let i=0;i<this.c.length;i++)s+=this.c[i].size();return s;}}
const CT=(function b(d){return d?new Br([b(d-1),b(d-1),new Le(d)]):new Le(1);})(9);function cnt(n){return n.kind==='leaf'?1:n instanceof Br?n.c.reduce((a,x)=>a+cnt(x),0):0;}
K.classes=[()=>{let s=0;for(let i=0;i<40;i++)s+=CT.size()+cnt(CT);return s;}];
// JSON round trip
const JS=JSON.stringify(RECS.slice(0,600));K.json=[()=>{let t=0;for(let i=0;i<20;i++){const v=JSON.parse(JS);v[3].score=i;t+=JSON.stringify(v).length;}return t;}];
const out={};
for(const k in K){const fn=K[k][0];const t=[];let c;for(let r=0;r<14;r++){const a=now();c=fn();t.push(now()-a);}const z=t.slice(6).sort((a,b)=>a-b);out[k]=[z[z.length>>1],String(c)];}
let as=0;const ta=[];async function step(i){return i&7;}async function chain(n){let s=0;for(let i=0;i<n;i++)s+=await step(i);return s;}
for(let r=0;r<14;r++){const a=now();as=await chain(20000);ta.push(now()-a);}const z=ta.slice(6).sort((a,b)=>a-b);out.async=[z[z.length>>1],String(as)];
console.log(JSON.stringify(out));
