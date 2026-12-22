#!/usr/bin/env python3
"""Split the pilot's in-scope spec sections into numbered units. Every non-blank line of an in-scope section lands in exactly one unit."""
import re,json,glob,sys,hashlib
OUT=sys.argv[1]
# whole file (None) or the section numbers in scope (a number takes its subsections)
SCOPE={'005':['2','2.1','2.3','2.5'],'039':None,'104':['2','3','4','12'],'130':None,
 '136':['1','2','3.1','3.3','3.4','3.5','3.8','4','6','8','9','10','11'],'137':None,'154':['3','5','9','10','12'],'155':None}
NARROW={'005':True}
WORDS=re.compile(r"\b(must|never|only|refus\w*|shall|cannot|may not|at most|at least|always|exactly|no agent|not allowed|requires?|within|default)\b|\d+ ?(ms|s|KiB|MiB|seconds|minutes|days)\b|\b0[67]00\b",re.I)
allu=[];rep=[]
for n,keep in SCOPE.items():
    f=glob.glob(f'specs/{n}-*.md')[0]; L=open(f).read().split('\n')
    i=0
    if L[0]=='---': i=L.index('---',1)+1
    sec='0';title='(preamble)';secs={};order=[]
    fence=False
    for ln in range(i,len(L)):
        l=L[ln]
        if l.lstrip().startswith('```'): fence=not fence
        m=None if fence else re.match(r'^(#{1,5}) (.*)',l)
        if m:
            t=m.group(2); k=re.match(r'(\d+(?:\.\d+)*)\.? ',t)
            if k: sec=k.group(1)
            elif len(m.group(1))>1: sec=sec.split('~')[0]+'~'+re.sub(r'\W+','-',t)[:20]
            title=t
        if sec not in secs: secs[sec]=(title,[]);order.append(sec)
        secs[sec][1].append((ln+1,l))
    def inn(s):
        b=s.split('~')[0]
        if keep is None: return True
        if NARROW.get(n): return b in keep
        return any(b==k or b.startswith(k+'.') for k in keep)
    ins=[s for s in order if inn(s)]; outs=[s for s in order if not inn(s)]
    us=[]
    for s in ins:
        cur=[];fence=False
        def flush():
            t='\n'.join(x[1] for x in cur).strip()
            if t: us.append((s,cur[0][0],cur[-1][0],t))
            cur.clear()
        for ln,l in secs[s][1]:
            isf=l.lstrip().startswith('```')
            if not fence and not isf:
                if not l.strip(): flush();continue
                if re.match(r'^\s*([-*]|\d+\.) ',l) or l.lstrip().startswith('|') or l.startswith('#'): flush()
            cur.append((ln,l))
            if isf: fence=not fence
        flush()
    us=[u for u in us if not re.fullmatch(r'[|:\- ]+',u[3])]
    c={}
    rows=[]
    for s,a,b,t in us:
        c[s]=c.get(s,0)+1
        rows.append(dict(id=f'{n}/{s}#{c[s]}',lines=[a,b],heading=secs[s][0],strong=bool(WORDS.search(t)) and not t.startswith('#'),sha=hashlib.sha256(t.encode()).hexdigest()[:10],text=t))
    with open(f'{OUT}/{n}.jsonl','w') as g:
        for r in rows: g.write(json.dumps(r,ensure_ascii=False)+'\n')
    with open(f'{OUT}/{n}.md','w') as g:
        last=None
        for r in rows:
            g.write(f"\n[{r['id']}]{' *' if r['strong'] else ''} {r['text']}\n")
    allu+=rows
    rep.append((n,len(rows),sum(r['strong'] for r in rows),sum(len(r['text'].split()) for r in rows),[f"{s} {secs[s][0]}"[:60] for s in outs]))
ids=[r['id'] for r in allu]; assert len(ids)==len(set(ids)),[x for x in ids if ids.count(x)>1][:5]
for r in rep: print(r[0],'units',r[1],'strong',r[2],'words',r[3],'| out:',r[4])
print('TOTAL',len(allu),sum(r['strong'] for r in allu),sum(len(r['text'].split()) for r in allu))
