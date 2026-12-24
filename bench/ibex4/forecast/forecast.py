# Forecasts Ibex4's time relative to Bun: each application's profile shares times a remaining-time factor.
import json,math,os
per=json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'bun-profile.json')))
G='GC (mark/sweep/pause)'; A='allocation slow path/malloc'
F={ # category: (low, central, high ambition) remaining time
 'stub: property access':(0.75,0.50,0.30),'strings':(0.90,0.72,0.58),'compiled JS':(1.0,0.92,0.82),G:(1.0,0.92,0.80),A:(1.0,0.90,0.80),
 'stub: allocate':(1.0,0.80,0.60),'stub: call':(0.9,0.65,0.45),'stub: other':(1.0,0.80,0.60),'runtime C++ other':(1.0,0.95,0.85),'stub: Map/Set':(1.0,0.90,0.75)}
tot={}
for i,n in enumerate(('low','central','high')):
    r={a:sum(v*F.get(k,(1,1,1))[i] for k,v in c.items()) for a,c in per.items()}; tot[n]=r
    print(f'{n:8s} geomean {math.exp(sum(map(math.log,r.values()))/len(r)):.3f}  '+' '.join(f'{a[:8]} {x:.2f}' for a,x in r.items()))
print('\ncontribution to the central saving, mean points over ten apps:')
con={k:sum(c.get(k,0) for c in per.values())/len(per)*(1-f[1])*100 for k,f in F.items()}; hi={k:sum(c.get(k,0) for c in per.values())/len(per)*(1-f[2])*100 for k,f in F.items()}
for k in sorted(con,key=con.get,reverse=True): print(f'  {k:30s} central {con[k]:4.1f}  high {hi[k]:4.1f}')
print(f'  {"sum":30s} central {sum(con.values()):4.1f}  high {sum(hi.values()):4.1f}')
