// What a compiler can see without running the program: names used together at creation sites (strong), names read off one variable (weak), methods per class.
import {parse} from './acorn.mjs';
export function analyze(src){
  const ast=parse(src,{ecmaVersion:'latest',sourceType:'module',allowHashBang:true}); const fnRet=new Map(); let R;
  const kn=p=>p.computed?null:p.key.type==='Identifier'?p.key.name:(p.key.type==='Literal'&&typeof p.key.value==='string')?p.key.value:null;
  for(let pass=0;pass<2;pass++){ const groups=[],weak=[],cls=new Map(),sites=new Map(); R={groups,weak,cls,sites};
    const G=()=>{ const g={names:new Set(),inc:new Set()}; groups.push(g); return g; };
    const C=n=>{ let c=cls.get(n); if(!c) cls.set(n,c={own:G(),methods:new Set(),sup:null}); return c; };
    const look=(sc,n)=>{ for(let s=sc;s;s=s.up) if(s.vars.has(n)) return s.vars.get(n); return null; };
    const val=(e,sc,hint)=>{ if(!e) return null; if(e.type==='ObjectExpression') return e.__g||(e.__g=null); if(e.type==='Identifier') return look(sc,e.name); if(e.type==='NewExpression'&&e.callee.type==='Identifier') return C(e.callee.name).own; if(e.type==='CallExpression'&&e.callee.type==='Identifier') return fnRet.get(e.callee.name)||null; if(e.type==='AssignmentExpression') return val(e.right,sc); if(e.type==='ThisExpression') return sc.self; return null; };
    const fn=(node,sc,self,name)=>{ const s={up:sc,vars:new Map(),self,uses:new Map(),name}; for(const p of node.params) go(p,s); if(node.body.type==='BlockStatement') node.body.body.forEach(x=>go(x,s)); else { go(node.body,s); ret(node.body,s); } for(const u of s.uses.values()) if(u.size>1) weak.push(u); };
    const ret=(e,sc)=>{ const g=val(e,sc); if(g&&sc.name) fnRet.set(sc.name,{names:new Set(g.names),inc:new Set()}); };
    const protoOf=l=>l.type==='MemberExpression'&&!l.computed&&l.object.type==='MemberExpression'&&!l.object.computed&&l.object.property.name==='prototype'&&l.object.object.type==='Identifier'?l.object.object.name:null;
    const klass=(node,sc,name)=>{ const c=C(name||node.id?.name||'#'+node.start); if(node.superClass){ if(node.superClass.type==='Identifier') c.sup=node.superClass.name; go(node.superClass,sc); }
      for(const m of node.body.body){ if(m.type==='MethodDefinition'){ const k=kn(m); if(k&&!m.static&&k!=='constructor') c.methods.add(k); fn(m.value,sc,m.static?G():c.own); } else if(m.type==='PropertyDefinition'){ const k=kn(m); if(k&&!m.static) c.own.names.add(k); if(m.value) go(m.value,{up:sc,vars:new Map(),self:c.own,uses:new Map()}); } else if(m.body) m.body.forEach(x=>go(x,sc)); } };
    const obj=(node,sc)=>{ const g=node.__g=G(); for(const p of node.properties){ if(p.type==='SpreadElement'){ const v=val(p.argument,sc); if(v) g.inc.add(v); go(p.argument,sc); continue; } const k=kn(p); if(k) g.names.add(k); if(p.computed) go(p.key,sc); if(p.value.type==='FunctionExpression') fn(p.value,sc,g); else go(p.value,sc); } return g; };
    function go(node,sc){ if(!node||typeof node.type!=='string') return; switch(node.type){
      case 'ObjectExpression': obj(node,sc); return;
      case 'ClassDeclaration': case 'ClassExpression': klass(node,sc); return;
      case 'FunctionDeclaration': fn(node,sc,C(node.id?.name||'#'+node.start).own,node.id?.name); return;
      case 'FunctionExpression': fn(node,sc,G(),node.id?.name); return;
      case 'ArrowFunctionExpression': fn(node,sc,sc.self); return;
      case 'ReturnStatement': if(node.argument){ go(node.argument,sc); ret(node.argument,sc); } return;
      case 'VariableDeclarator': if(node.init){ const n=node.id.type==='Identifier'?node.id.name:null; if(node.init.type==='ClassExpression') klass(node.init,sc,n||undefined); else if(node.init.type==='FunctionExpression'&&n) fn(node.init,sc,C(n).own,n); else if(node.init.type==='ArrowFunctionExpression') fn(node.init,sc,sc.self,n); else go(node.init,sc); if(n){ const g=val(node.init,sc); if(g) sc.vars.set(n,g); } } go(node.id,sc); return;
      case 'AssignmentExpression': { const l=node.left,p=protoOf(l); if(p){ C(p).methods.add(l.property.name); if(node.right.type==='FunctionExpression'){ fn(node.right,sc,C(p).own); return; } }
        if(l.type==='MemberExpression'&&!l.computed&&l.property.type==='Identifier'){ if(l.property.name==='prototype'&&l.object.type==='Identifier'&&node.right.type==='ObjectExpression'){ const g=obj(node.right,sc); g.names.forEach(k=>C(l.object.name).methods.add(k)); return; } const g=val(l.object,sc); if(g) g.names.add(l.property.name); }
        go(node.right,sc); if(l.type==='Identifier'){ const g=val(node.right,sc); if(g) sc.vars.set(l.name,g); } go(l,sc); return; }
      case 'MemberExpression': if(!node.computed&&node.property.type==='Identifier'){ const n=node.property.name; sites.set(n,(sites.get(n)||0)+1); const b=node.object.type==='Identifier'?node.object.name:node.object.type==='ThisExpression'?'this':null; if(b){ let u=sc.uses.get(b); if(!u) sc.uses.set(b,u=new Set()); u.add(n); } } go(node.object,sc); if(node.computed) go(node.property,sc); return; }
      for(const k in node){ if(k==='type'||k==='start'||k==='end'||k==='__g') continue; const v=node[k]; if(Array.isArray(v)) v.forEach(c=>go(c,sc)); else if(v&&typeof v.type==='string') go(v,sc); } }
    const top={up:null,vars:new Map(),self:G(),uses:new Map()}; go(ast,top); for(const u of top.uses.values()) if(u.size>1) weak.push(u); }
  for(const c of R.cls.values()){ let s=c.sup,i=0; c.all=new Set(c.methods); while(s&&R.cls.has(s)&&i++<12){ const p=R.cls.get(s); c.own.inc.add(p.own); p.methods.forEach(m=>c.all.add(m)); s=p.sup; } }
  for(let i=0;i<4;i++) for(const g of R.groups) for(const h of g.inc) for(const n of h.names) g.names.add(n);
  return {groups:R.groups.filter(g=>g.names.size&&g.names.size<=64).map(g=>[...g.names]),weak:R.weak.map(u=>[...u]),methods:[...R.cls.values()].filter(c=>c.all.size).map(c=>[...c.all]),sites:R.sites};
}
