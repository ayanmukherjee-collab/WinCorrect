"""CPU trainer. Usage: python neural.py english_pairs.txt phinc.csv"""
import csv, re, sys, collections, random, struct
from pathlib import Path

def examples(path,heldout):
    with open(path,encoding='utf-8-sig',newline='') as f:
        for i,row in enumerate(csv.DictReader(f)):
            if (i%10==0)!=heldout:continue
            line=re.sub(r'https?://\S+|[@#]\S+|\b\w*\d\w*\b',' ',row['Sentence'].lower())
            for clause in re.split(r'[.!?;\n]',line):
                ws=re.findall(r'[a-z]+',clause)
                for j in range(1,len(ws)):
                    yield (ws[j-2] if j>=2 else '_',ws[j-1],ws[j])

def train(pairs,phinc):
    import torch as t
    from torch import nn
    import numpy as np
    t.set_num_threads(4)
    t.manual_seed(319)
    rng=random.Random(319)
    data=list(examples(phinc,False))
    english=[];weights=[]
    for line in Path(pairs).read_text(encoding='utf-8-sig').splitlines():
        a,b,n=line.split()
        if re.fullmatch('[a-z]{1,24}',a) and re.fullmatch('[a-z]{1,24}',b):
            english.append(('_',a,b));weights.append(float(n)**0.85)
    data.extend(rng.choices(english,weights=weights,k=65000))
    counts=collections.Counter(w for row in data for w in row[1:] if len(w)<=24)
    vocab=['?','_']+[w for w,n in counts.most_common(3070) if n>=5]
    ids={w:i for i,w in enumerate(vocab)}
    X=t.tensor([[ids.get(w,0) for w in row] for row in data if row[2] in ids])
    print('Training rows',len(X),'vocab',len(vocab),flush=True)
    model=nn.Sequential(nn.Embedding(len(vocab),24),nn.Flatten(),nn.Dropout(.12),
                        nn.Linear(48,32),nn.Tanh(),nn.Linear(32,len(vocab)))
    opt=t.optim.AdamW(model.parameters(),lr=.012)
    for epoch in range(7):
        loss=0
        for batch in X[t.randperm(len(X))].split(512):
            opt.zero_grad(set_to_none=True)
            v=nn.functional.cross_entropy(model(batch[:,:2]),batch[:,2])
            v.backward();opt.step()
            loss+=float(v.detach())*len(batch)
        print(epoch+1,round(loss/len(X),4),flush=True)
    dest=Path(__file__).parent/'data'/'swar.nn'
    with dest.open('wb') as f:
        f.write(b'SWR1'+struct.pack('<I',len(vocab)))
        for word in vocab:f.write(word.encode()+b'\0')
        for p in model.parameters():
            a=p.detach().numpy()
            if a.ndim==2:
                scale=np.maximum(abs(a).max(axis=1),1e-7)/127
                f.write(scale.astype('<f4').tobytes())
                f.write(np.rint(a/scale[:,None]).astype('i1').tobytes())
            else:f.write(a.astype('<f4').tobytes())
    print(sum(p.numel() for p in model.parameters()),'parameters',dest.stat().st_size,'bytes')
if __name__=='__main__':train(*sys.argv[1:])
