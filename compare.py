"""Run python compare.py [old project] [optional previous research folder]."""
import sys,subprocess,pathlib,time,statistics,ctypes,csv,re,json,os
root=pathlib.Path(__file__).resolve().parent
os.chdir(root)
old=pathlib.Path(sys.argv[1]) if len(sys.argv)>1 else pathlib.Path.home()/'Downloads'/'hinglish-autocorrect'
sys.path.insert(0,str(old))
sys.dont_write_bytecode=True
if len(sys.argv)>2 and sys.argv[2]=='worker':
    rows=sys.stdin.read().splitlines()
    start=time.perf_counter_ns()
    from engine import Engine
    e=Engine()
    init=(time.perf_counter_ns()-start)/1e6
    results=[]
    for row in rows:
        group,ctx,w,target=row.split('\t')
        prev=tuple(ctx.split())
        start=time.perf_counter_ns()
        v=e.correct(w,prev,not prev)
        results.append((time.perf_counter_ns()-start,v or w))
    class PM(ctypes.Structure):
        _fields_=[('cb',ctypes.c_uint32),('faults',ctypes.c_uint32),('peak',ctypes.c_size_t),('ws',ctypes.c_size_t),('rest',ctypes.c_size_t*6)]
    a=PM()
    assert ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(-1),ctypes.byref(a),ctypes.sizeof(a))
    print(init,a.ws,a.peak)
    for t,v in results: print(t,v)
    sys.exit()
import benchmark as b
rows=[]
for group,samples in [('English',b.ENGLISH),('Mixed',b.MIXED)]:
    for sentence in samples.strip().splitlines():
        words=sentence.split()
        for i,w in enumerate(words):
            ctx=' '.join(words[max(0,i-2):i])
            rows.append(('Clean',ctx,w,w))
            if len(w)<4:continue
            j=len(w)//2-1
            rows.append((group,ctx,w[:j]+w[j+1:],w))
            if w[j]!=w[j+1]:rows.append((group,ctx,w[:j]+w[j+1]+w[j]+w[j+2:],w))
def run(rows,n):
    data=''.join('\t'.join(r)+'\n' for r in rows).encode()
    for name,cmd in [('Python',[sys.executable,'-B',__file__,str(old),'worker']),('Rust',[str(root/'WinCorrect.exe'),'--bench'])]:
        runs=[]
        for _ in range(n):
            out=subprocess.run(cmd,input=data,stdout=subprocess.PIPE,check=True).stdout.decode().splitlines()
            init,ws,peak=map(float,out[0].split())
            stats={'load_ms':init,'end_MiB':ws/2**20,'peak_MiB':peak/2**20}
            assert len(out)==len(rows)+1
            for group in sorted(set(x[0] for x in rows)):
                times=[]; good=wrong=0
                for (g,ctx,w,target),line in zip(rows,out[1:]):
                    if g!=group:continue
                    t,v=line.split(' ',1)
                    times.append(int(t)/1e6)
                    if v==target:good+=1
                    elif v!=w:wrong+=1
                stats.update({group+'_'+k:v for k,v in dict(n=len(times),exact=good,wrong=wrong,mean_ms=statistics.mean(times),median_ms=statistics.median(times),p95_ms=sorted(times)[int(len(times)*.95)]).items()})
            runs.append(stats)
        print(name,n,'runs',json.dumps({k:round(statistics.median(r[k] for r in runs),5) for k in stats}),flush=True)
run(rows,5)
if len(sys.argv)>2:
    src=pathlib.Path(sys.argv[2])
    extra=[]
    for line in (src/'eval.txt').read_text().splitlines():
        if ':' in line:
            target,words=line.lower().split(':',1)
            for w in words.split():extra.append(('Spelling','',w,target.strip()))
    for i,row in enumerate(csv.DictReader((src/'phinc.csv').open(encoding='utf-8-sig'))):
        if i%10:continue
        for clause in re.split(r'[.!?;\n]',re.sub(r'https?://\S+|[@#]\S+|\b\w*\d\w*\b',' ',row['Sentence'].lower())):
            words=re.findall('[a-z]+',clause)
            for j,w in enumerate(words):
                extra.append(('PHINC',' '.join(words[max(0,j-2):j]),w,w))
    run(extra,1)
    import sqlite3
    db=sqlite3.connect('file:data/suggest.db?mode=ro',uri=True)
    n=shown=first=top3=0
    for group,prev,w,_ in extra:
        if group!='PHINC' or not prev:continue
        n+=1
        opts=[]
        for ctx in dict.fromkeys([prev,prev.split()[-1]]):
            row=db.execute("select options from suggestions where ctx=?",(ctx,)).fetchone()
            if row:opts.extend(a for a in row[0].split() if a not in opts)
        if opts:
            shown+=1
            first+=opts[0]==w
            top3+=w in opts[:3]
    print('PHINC word-only predictions',dict(n=n,shown=shown,first=first,top3=top3))
