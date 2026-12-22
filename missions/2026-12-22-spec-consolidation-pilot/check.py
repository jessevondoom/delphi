#!/usr/bin/env python3
"""Fails when a unit has no verdict, a verdict names no real rule, a citation is unknown, or a loss is open."""
import json,glob,re,collections,os
H=os.path.dirname(os.path.abspath(__file__))
units={}
for f in sorted(glob.glob(H+'/units/*.jsonl')):
    for l in open(f):
        r=json.loads(l); units[r['id']]=r
spec=open(H+'/daemon.md').read()
rules=set(re.findall(r'\bD-\d+[a-z]?\b',spec))
def exp(s):
    """Unit ids in a citation: full ids, `#4` after a full id, and ranges (`#4 to #7`, `155/3.1#4 to 155/3.1#7`)."""
    out=[];base=None;prev=None;end=0
    for m in re.finditer(r'(?:(\d{3})/([\w.~-]+))?#(\d+)',s):
        if m.group(1): base=f'{m.group(1)}/{m.group(2)}'
        if base is None: continue
        n=int(m.group(3)); rng=prev and prev[0]==base and re.fullmatch(r'\s*(to|-|–)\s*',s[end:m.start()])
        out+=[f'{base}#{i}' for i in range(prev[1]+1 if rng else n,n+1)]
        prev=(base,n); end=m.end()
    return out
cited=set()
for b in re.findall(r'\[([^\]]*#\d+[^\]]*)\]',spec): cited|=set(exp(b))
bad=sorted(c for c in cited if c not in units)
V={'kept','changed','lost','record','elsewhere','retired'}
seen={};err=[]
for f in sorted(glob.glob(H+'/map/*.jsonl')):
    for l in open(f):
        if not l.strip(): continue
        r=json.loads(l); u=r['unit']
        if u in seen: err.append(f'twice: {u}')
        seen[u]=r
        if u not in units: err.append(f'unknown unit: {u}')
        if r['verdict'] not in V: err.append(f"bad verdict: {u} {r['verdict']}")
        if r['verdict']=='kept' and not r.get('rules'): err.append(f'kept with no rule: {u}')
        for d in r.get('rules',[]):
            if d not in rules: err.append(f'no such rule: {u} -> {d}')
miss=[u for u in units if u not in seen]
c=collections.Counter(r['verdict'] for r in seen.values())
op=[u for u,r in seen.items() if r['verdict'] in('lost','changed') and not r.get('operator')]
print('units',len(units),'mapped',len(seen),dict(c))
print('rules',len(rules),'cited units',len(cited),'unknown citations',len(bad),bad[:8])
print('missing',len(miss),miss[:8]); print('errors',len(err),err[:8]); print('open losses or changes',len(op),op[:12])
raise SystemExit(bool(miss or err or op or bad))
