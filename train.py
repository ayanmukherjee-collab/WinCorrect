"""Optional offline rebuild using the original English pairs and PHINC CSV."""
from pathlib import Path
import collections,csv,re,sqlite3,sys
counts=collections.defaultdict(collections.Counter)
for line in Path(sys.argv[1]).open(encoding='utf-8-sig'):
    left,right,n=line.split()
    if left.isalpha() and right.isalpha():counts[left][right]+=int(n)
mix=collections.defaultdict(collections.Counter)
for i,row in enumerate(csv.DictReader(open(sys.argv[2],encoding='utf-8-sig'))):
    if i%10==0:continue
    text=re.sub(r'https?://\S+|[@#]\S+|\b\w*\d\w*\b',' ',row['Sentence'].lower())
    for clause in re.split(r'[.!?;\n]',text):
        words=re.findall('[a-z]+',clause)
        for j,w in enumerate(words):
            for size in (1,2):
                if j>=size:mix[' '.join(words[j-size:j])][w]+=1
for ctx,values in mix.items():
    for w,n in values.items():
        if n>=3:counts[ctx][w]+=n*150000
db=sqlite3.connect(Path(__file__).parent/'data'/'suggest.db')
db.executescript('drop table if exists suggestions; create table suggestions(ctx text primary key, options text) without rowid;')
db.executemany('insert into suggestions values(?,?)',((ctx,' '.join(w for w,_ in v.most_common(8))) for ctx,v in sorted(counts.items())))
db.commit()
print(len(counts),'contexts')
