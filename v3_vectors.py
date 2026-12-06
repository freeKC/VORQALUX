#!/usr/bin/env python3
"""Independent laboratory oracle; D1 logical catalog and XOR product code.
No RaptorQ, RS decoder, optical/codec or wearable implementation.
"""
import argparse, hashlib, itertools, json, struct
from pathlib import Path
ROOT=Path(__file__).resolve().parent
FIXTURE=ROOT/'fixtures'/'research_v3.json'

def sha(x): return hashlib.sha256(x).digest()
def blob_id(x): return sha(b'VQ3-BLOB\0'+struct.pack('>Q',len(x))+x)
def catalog(chunks):
    if any(not c for c in chunks): raise ValueError('empty chunk')
    size=sum(map(len,chunks)); digest=hashlib.sha256(); entries=[]; offset=0
    for c in chunks:
        digest.update(c); entries.append(struct.pack('>QQ',offset,len(c))+blob_id(c)); offset+=len(c)
    return b'VQD1'+struct.pack('>QQ',size,len(chunks))+digest.digest()+b''.join(entries)
def catalog_id(data): return sha(b'VQ3-CATALOG\0'+data)
def parse_catalog(data, max_entries=10000):
    if len(data)<52 or data[:4]!=b'VQD1': raise ValueError('header')
    size,n=struct.unpack_from('>QQ',data,4)
    if n>max_entries or len(data)!=52+48*n: raise ValueError('size')
    offset=0; entries=[]
    for i in range(n):
        p=52+48*i; o,l=struct.unpack_from('>QQ',data,p)
        if o!=offset or not l or l>size-offset: raise ValueError('bounds')
        entries.append((o,l,data[p+16:p+48])); offset+=l
    if offset!=size: raise ValueError('coverage')
    return size,data[20:52],entries

def xor(values):
    values=list(values)
    if not values: raise ValueError('empty xor')
    out=bytearray(len(values[0]))
    for v in values:
        if len(v)!=len(out): raise ValueError('length')
        for i,b in enumerate(v): out[i]^=b
    return bytes(out)
def coords(shape): return itertools.product(*(range(s) for s in shape))
def line_coords(shape,axis):
    rest=shape[:axis]+shape[axis+1:]
    for c in coords(rest):
        yield [c[:axis]+(i,)+c[axis:] for i in range(shape[axis])]
def encode(shape, values):
    a=dict(zip(coords(shape), values)); shape=list(shape)
    for axis in range(len(shape)):
        shape[axis]+=1
        for line in line_coords(tuple(shape),axis):
            a[line[-1]]=xor(a[c] for c in line[:-1])
    return tuple(shape),a

def recover(shape,received):
    a=dict(received); change=True
    while change:
        change=False
        for axis in range(len(shape)):
            for line in line_coords(shape,axis):
                miss=[c for c in line if c not in a]
                if not miss:
                    if any(xor(a[c] for c in line)): raise ValueError('syndrome')
                elif len(miss)==1:
                    a[miss[0]]=xor(a[c] for c in line if c in a); change=True
    return a

def expect_error(fn):
    try: fn()
    except ValueError: return
    raise AssertionError('expected rejection')

def vectors():
    chunks=[b'VORQALUX',bytes(range(16)),b'VORQALUX']
    d=catalog(chunks); size,h,entries=parse_catalog(d)
    assert size==32 and h==sha(b''.join(chunks)) and entries[0][2]==entries[2][2]
    assert parse_catalog(catalog([]))[0]==0
    expect_error(lambda:parse_catalog(d[:-1])); bad=bytearray(d);bad[59]=1
    expect_error(lambda:parse_catalog(bad)); assert catalog_id(d)!=catalog_id(d[:-1])
    result={'catalog_hex':d.hex(),'catalog_id':catalog_id(d).hex(),'file_sha256':h.hex(),'blob_ids':[blob_id(c).hex() for c in chunks],'empty_catalog_hex':catalog([]).hex(),'product':[]}
    for dims,loss in [((3,4),[(1,i) for i in range(5)]),((2,3,2),[(0,j,k) for j in range(4) for k in range(3)])]:
        vals=[sha(bytes(c))[:8] for c in coords(dims)]
        ext,full=encode(dims,vals); obs={c:v for c,v in full.items() if c not in loss}; assert recover(ext,obs)==full
        bad=dict(full); first=next(iter(bad)); bad[first]=bytes([bad[first][0]^1])+bad[first][1:]; expect_error(lambda:recover(ext,bad))
        result['product'].append({'source_shape':dims,'extended_shape':ext,'symbol_bytes':8,'sources':[v.hex() for v in vals],'encoded':[full[c].hex() for c in coords(ext)],'erasures':loss})
    ext,full=encode((3,3),[bytes([i]) for i in range(9)])
    rectangle={(0,0),(0,1),(1,0),(1,1)}
    obs={c:v for c,v in full.items() if c not in rectangle}
    assert len(recover(ext,obs))==len(obs)
    result['unrecoverable_rectangle']={'source_shape':[3,3],'erasures':sorted(rectangle),'expected':'incomplete'}
    return result
if __name__=='__main__':
    parser=argparse.ArgumentParser();g=parser.add_mutually_exclusive_group(required=True);g.add_argument('--write',action='store_true');g.add_argument('--check',action='store_true');args=parser.parse_args()
    data=json.dumps(vectors(),indent=2,sort_keys=True)+'\n'
    if args.write: FIXTURE.write_text(data)
    else: assert FIXTURE.read_text()==data, 'fixture mismatch'
    print('PASS: D1 catalog, duplicate blob identity, empty/truncated/invalid catalog, XOR product 2D and 3D, corrupted syndrome, incomplete rectangle')
