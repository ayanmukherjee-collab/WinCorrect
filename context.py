"""Train the longer context layer locally, keeping the shipped SWR1 network fixed.
Usage: python context.py path/to/phinc.csv
"""
import csv, re, struct, sys, zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent

def examples(path, heldout, column="Sentence"):
    with open(path, encoding="utf-8-sig", newline="") as f:
        for i, row in enumerate(csv.DictReader(f)):
            if (i % 10 == 0) != heldout:
                continue
            line = re.sub(r'https?://\S+|[@#]\S+|\b\w*\d\w*\b', ' ', row[column].lower())
            for clause in re.split(r'[.!?;\n]', line):
                words = re.findall('[a-z]+', clause)
                for j in range(1, len(words)):
                    yield words[max(0,j-5):j], words[j]

def train(path):
    import torch as t
    import numpy as np
    from torch.nn import functional as F
    t.manual_seed(319)
    t.set_num_threads(4)
    raw = (ROOT/'data/swar.nn').read_bytes()
    tag, n = struct.unpack_from('<4sI',raw)
    assert tag == b'SWR1'
    *vocab, weights = raw[8:].split(b'\0',n)
    ids = {w.decode():i for i,w in enumerate(vocab)}
    offset = 0
    def tensor(size, dtype='<f4'):
        nonlocal offset
        v=np.frombuffer(weights,dtype=dtype,count=size,offset=offset)
        offset+=v.nbytes
        return t.tensor(v,dtype=t.float32)
    def matrix(r,c):
        return tensor(r)[:,None]*tensor(r*c,'i1').view(r,c)
    embed=matrix(n,24)
    hidden,bias=matrix(32,48),tensor(32)
    output,prior=matrix(n,32),tensor(n)
    # Positions three, four and five back. Missing words contribute exactly zero.
    rows=[]
    for column in ("Sentence","English_Translation"):
        for ctx,w in examples(path,False,column):
            if len(ctx)>=3 and w in ids:
                rows.append([ids.get(k,0) for k in reversed(ctx)]+[1]*(5-len(ctx))+[ids[w]])
    x=t.tensor(rows)
    recent=embed[x[:,[1,0]]].flatten(1)@hidden.T+bias
    older=(embed[x[:,2:5]]*(x[:,2:5]!=1).unsqueeze(-1)).flatten(1)
    layer=t.zeros(32,72,requires_grad=True)
    opt=t.optim.AdamW([layer],lr=.005,weight_decay=.15)
    for epoch in range(3):
        total=0.
        for ix in t.randperm(len(rows)).split(512):
            opt.zero_grad(set_to_none=True)
            state=t.tanh(recent[ix]+F.dropout(older[ix],.30)@layer.T)
            loss=F.cross_entropy(state@output.T+prior,x[ix,5])
            loss.backward()
            opt.step()
            total+=float(loss.detach())*len(ix)
        print('training examples',len(rows),'epoch',epoch+1,'loss',round(total/len(rows),4),flush=True)
    a=layer.detach().numpy()
    scale=np.maximum(abs(a).max(axis=1),1e-7)/127
    out=struct.pack('<4sI',b'CTX5',zlib.crc32(raw))+scale.astype('<f4').tobytes()+np.rint(a/scale[:,None]).astype('i1').tobytes()
    (ROOT/'data/context.bin').write_bytes(out)
    print('context.bin', len(out), 'bytes')
    phrases(path)

def phrases(path):
    # Keep only recurrent phrases composed entirely of words in the base vocabulary.
    from collections import Counter, defaultdict
    raw=(ROOT/'data/swar.nn').read_bytes()
    n=struct.unpack_from('<I',raw,4)[0]
    vocab={w.decode() for w in raw[8:].split(b'\0',n)[:n]}
    counts=defaultdict(Counter)
    for column in ('Sentence','English_Translation'):
        for ctx,w in examples(path,False,column):
            if w not in vocab:continue
            for size in range(3,len(ctx)+1):
                key=ctx[-size:]
                if all(t in vocab for t in key):
                    counts[' '.join(key)][w]+=1
    with (ROOT/'data/common_context.txt').open('w', encoding='ascii') as out:
        for key,vals in sorted(counts.items()):
            choices=[w for w,n in vals.most_common(2) if n>=3 and n/sum(vals.values())>=.30]
            if choices: print(key+'='+' '.join(choices),file=out)

if __name__ == '__main__':
    train(sys.argv[1])
