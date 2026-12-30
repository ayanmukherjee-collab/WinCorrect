"""Evaluate the shipped Rust predictor with unmodified held-out contexts."""
import subprocess,statistics,sys,os
from pathlib import Path
from neural import examples
root=Path(__file__).resolve().parent
exe=Path(sys.argv[2]).resolve() if len(sys.argv)>2 else root/'WinCorrect.exe'
rows=list(examples(sys.argv[1],True))
for letters in [0,2]:
    data=''.join(f"{a+' ' if a!='_' else ''}{b}\t{w[:letters]}\t{w}\n" for a,b,w in rows if len(w)>letters).encode()
    runs={i:[] for i in range(5)}
    for order in [[0,1,2,3,4],[4,3,2,1,0],[1,3,0,2,4]]:
        for mode in order:
            stats=list(map(int,subprocess.check_output([exe,'--evaluate',str(mode)],input=data,cwd=root).split()))
            runs[mode].append(stats)
            if len(runs[mode])==1:print('first',letters,mode,stats,flush=True)
    for mode,stats in runs.items():
        n,show,one,three,mean,med,p95,ram,private=map(statistics.median,zip(*stats))
        print(f'{letters=} {mode=} {n=} {show=} {one=} {three=} top1 {one/n:.3%} top3 {three/n:.3%} mean/median/p95 us {mean/1000:.2f} {med/1000:.2f} {p95/1000:.2f} MiB {ram/2**20:.2f} private {private/2**20:.2f}',flush=True)
