"""Compare released 2-word model with this build on the same held-out inputs.
python compare_context.py PHINC.csv previous_folder [new_executable]
"""
from pathlib import Path
import sys, subprocess, statistics
from context import examples

root=Path(__file__).resolve().parent
old=Path(sys.argv[2]).resolve()
new=Path(sys.argv[3]).resolve() if len(sys.argv)>3 else root/'WinCorrect.exe'
def run(old_version, mode, data):
    exe, folder = (old/'Swar.exe', old) if old_version else (new,root)
    return subprocess.check_output([str(exe),*mode],cwd=folder,input=data).decode().splitlines()

for column in ['Sentence','English_Translation']:
    rows=list(examples(sys.argv[1],True,column))
    for length in [0,2]:
        for old_version in (True,False):
            n_ctx=2 if old_version else 5
            data=''.join(' '.join(ctx[-n_ctx:])+'\t'+w[:length]+'\t'+w+'\n' for ctx,w in rows if len(w)>length).encode()
            runs=[list(map(int,run(old_version,['--evaluate','2'],data)[0].split())) for _ in range(3)]
            count,_,one,three,mean,med,p95,ram,private=map(statistics.median,zip(*runs))
            print(column,length,n_ctx,count,one,three,f'top1 {one/count:.2%} top3 {three/count:.2%} median {med/1000:.1f}us p95 {p95/1000:.1f}us ws {ram/1048576:.1f} MiB',flush=True)
    cases=[]
    for ctx,w in rows:
        if len(w)<4 or len(w)>15: continue
        j=len(w)//2-1
        cases.append((ctx,w,w))
        cases.append((ctx,w[:j]+w[j+1:],w))
        if w[j]!=w[j+1]:cases.append((ctx,w[:j]+w[j+1]+w[j]+w[j+2:],w))
    for old_version in (True,False):
        n=2 if old_version else 5
        data=''.join('x\t'+' '.join(ctx[-n:])+'\t'+typo+'\t'+w+'\n' for ctx,typo,w in cases).encode()
        out=run(old_version,['--bench'],data)[1:]
        assert len(out)==len(cases)
        clean=changes=errors=hit=bad=0
        times=[]
        for (_,typo,w),line in zip(cases,out):
            ns,result=line.split(' ',1)
            times.append(int(ns))
            if typo==w:
                clean+=1
                changes+=result!=w
            else:
                errors+=1
                hit+=result==w
                bad+=result!=typo and result!=w
        print(column,n,'clean changed',changes,'/',clean,'synthetic restored',hit,'/',errors,'wrong replacements',bad,'median/p95 us',round(statistics.median(times)/1000,2),round(sorted(times)[int(.95*len(times))]/1000,2),flush=True)
