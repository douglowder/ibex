# usage: ablate.py LEVEL in.c out.c : cumulatively strips obligations from the walk (fn 8) in Ibex's own emitted C
import re,sys
L=int(sys.argv[1]); s=open(sys.argv[2]).read(); N='8'
a=s.index(f'int32_t ibex_aot_fn_{N}_body(VmState'); a=s.rindex('\n',0,a)+1; b=s.index(f'AotRes ibex_aot_fn_{N}_run(VmState',a); b=s.rindex('\n',0,b)+1
body=s[a:b]; tail=s[b:]; cnt={}
def sub(name,pat,rep,t,flags=re.S):
    t2,n=re.subn(pat,rep,t,flags=flags); cnt[name]=n; return t2
if L>=1: # property reads: the slot is known, so one load replaces the inline cache
    slots={0:2,1:1,2:0}; site=[0]
    for k in range(6): slots[3+2*k]=3+k%4; slots[4+2*k]=4+k%4
    parts=re.split(r'(?=^    \{ int _hit = 0; uint64_t _gv = ETAG_UNDEFINED;)',body,flags=re.M); out=[parts[0]]
    for p in parts[1:]:
        ic=int(re.search(r'&ics\[(\d+)u\]',p).group(1)); m=re.search(r'\} (r\d+) = _gv; \}\n|\} \} (r\d+) = _gv;\n',p); dst=m.group(1) or m.group(2)
        out.append('    { uint32_t _sv; memcpy(&_sv, cage + (uint32_t)r0 + 16 + %du * 4u, 4); %s = unpack_sv(cage, _sv); }\n'%(slots[ic],dst)+p[m.end():])
    cnt['reads']=len(parts)-1; body=''.join(out)
if L>=2: # interned tags: unequal pointers are unequal strings
    body=sub('tags',r'    \{ int _eq = (r\d+) == (r\d+);\n      if \(!_eq.*?\} if \((!?)_eq\) goto (L_pc_\d+); \}\n',r'    if (\3(\1 == \2)) goto \4;\n',body)
if L>=3: # known callee: no closure load, kind test, module test or entry table
    body=sub('native',r'      if \(!_fl_hit && \(_cv & PTAG_MASK\) == PTAG_OBJECT && cage\[\(uint32_t\)_cv\] == CELL_NATIVE_FN\).*?\n','',body)
    body=sub('entry',r'IbexAotRegFn _rf = aot_reg_entry\(vm, cage, ibex_aot_reg_fns, _cv\); if \(__builtin_expect\(_rf == NULL, 0\)\) \{.*?\} (?=\{ uint64_t \*_sr)','',body)
    body=sub('call',r'_rf\(vm, fp,',f'ibex_aot_fn_{N}_dir(vm, fp,',body)
    s=s[:a].replace('static inline __attribute__((always_inline)) int32_t ibex_aot_fn_7_body',f'static char *abl_limit; static AotRes ibex_aot_fn_{N}_dir(VmState *vm, CallFrame *fp, uint64_t cv, uint64_t tv, uint64_t a0, uint64_t a1, uint64_t a2, uint64_t a3);\nstatic inline __attribute__((always_inline)) int32_t ibex_aot_fn_7_body',1)+s[a:]
reg=re.search(r'__attribute__\(\(visibility\("hidden"\)\)\) AotRes ibex_aot_fn_%s_reg\(.*?\n\}\n'%N,tail,re.S).group(0); new=reg.replace('__attribute__((visibility("hidden"))) AotRes ibex_aot_fn_%s_reg('%N,'static AotRes ibex_aot_fn_%s_dir('%N)
if L>=4: # fuel and depth accounting
    body=body.replace('#define SAVE_BUDGET() do { vm->fuel_budget_left = budget; } while (0)','#define SAVE_BUDGET() ((void)0)').replace('#define RELOAD_BUDGET() do { budget = vm->fuel_budget_left; } while (0)','#define RELOAD_BUDGET() ((void)0)')
    body=body.replace('vm->aot_depth--; ',''); new=new.replace(' || budget <= 1u || vm->aot_depth >= IBEX_AOT_MAX_DEPTH','').replace('vm->fuel_budget_left = budget - 1u; vm->aot_depth++;','(void)budget;')
if L>=5: # guest registers mirrored to memory around calls, and reloaded after
    body=sub('spill',r'\{ uint64_t \*_sr = fp->regs; (?:_sr\[\d+\] = r\d+; )+\} (?=SAVE_BUDGET\(\); CallFrame)','',body)
    body=sub('reload',r'(RELOAD_BUDGET\(\); )\{ const uint64_t \*_rr = fp->regs; (?:r\d+ = _rr\[\d+\]; )+cage = vm->cage_base; \}( \} _cret)',r'\1\2',body)
    new=re.sub(r'    nr\[0\] = a0;.*?\n    ibex_aot_fill_undef\(.*?\n','',new)
if L>=6: # the guest call frame itself
    body=sub('frame',r'CallFrame \*_n = fp \+ 1; _n->dst_reg.*?_n->saved_ics = fm->ics; ','',body)
    body=sub('fpset',r'if \(__builtin_expect\(_cst != DISPATCH_BUDGET, 1\)\) vm->fp = fp; ','',body)
    new=re.sub(r'\{\n.*\n\}\n$','{\n    if (__builtin_expect((char *)__builtin_frame_address(0) < abl_limit, 0)) return ibex_aot_reg_slow(vm, fp, cv, tv, a0, a1, a2, a3);\n    return ibex_aot_fn_%s_run(vm, fp, a0, a1, a2, a3);\n}\n'%N,new,flags=re.S)
tail=tail.replace(reg,reg+(new if L>=3 else '')); i=s.index(body[:200]) if L<3 else s.index(f'int32_t ibex_aot_fn_{N}_body(VmState'); i=s.rindex('\n',0,i)+1
open(sys.argv[3],'w').write(s[:i]+body+tail); print('ablate',L,cnt,file=sys.stderr)
