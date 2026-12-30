"""Build compact completion priors using only the training rows and the supplied English pairs."""
from pathlib import Path
from neural import examples
from collections import Counter
import math,struct,sys,zlib
root=Path(__file__).resolve().parent/'data'
model=(root/'swar.nn').read_bytes()
vocab=model[8:].split(b'\0',3072)[:struct.unpack_from('<I',model,4)[0]]
hi=Counter(w for _,_,w in examples(sys.argv[2],False))
en=Counter()
for line in Path(sys.argv[1]).read_text(encoding='utf-8-sig').splitlines():
    a,b,n=line.split()
    en[b]+=int(n)**.85
total=sum(en.values())
out=bytearray(struct.pack('<I',zlib.crc32(model)))
for b in vocab:
    w=b.decode()
    # A little extra weight for common completions in casual mixed-language chat.
    count=hi[w]+32000*en[w]/total
    out.append(min(255,round(math.log1p(count)*28)))
(root/'prefix.bin').write_bytes(out)
print('Prefix weights',len(out))
