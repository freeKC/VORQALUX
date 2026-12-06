#!/usr/bin/env python3
"""Independent R2-Stripe/E3 and R3 mathematical fixtures. Not a modem.
Standard library only. Run --check or --write; no network or hardware.
"""
import argparse
import hashlib
import itertools
import json
import math
import struct
from pathlib import Path
from reference_vectors import crc32c, manifest, sha

FIXTURE = Path(__file__).parent / 'fixtures' / 'research_v2.json'

def u64(n):
    return struct.pack('>Q', n)

class Draw:
    def __init__(self, mid, eid):
        self.seed = sha(b'VQ-R2-STRIPE-v1' + mid + u64(eid))
        self.counter = 0
        self.words = []
    def below(self, n):
        assert 0 < n <= 2**64
        limit = (2**64 // n)*n
        while True:
            if not self.words:
                self.words = list(struct.unpack('>4Q', sha(self.seed + u64(self.counter))))
                self.counter += 1
            x = self.words.pop(0)
            if x < limit:
                return x % n

def mapping(mid, eid, C, K):
    assert len(mid)==32 and 1 <= C <= 0xfffffffe and 1 <= K <= 0xffffff
    r=Draw(mid,eid)
    W=min(C,(32,256,C)[eid%3])
    start=r.below((C+W-1)//W)*W
    size=min(W,C-start)
    j=r.below(K)
    degree=min(size,(2,4,8,16,32,64,128)[(eid//3)%7])
    selected=set()
    while len(selected)<degree:
        selected.add(start+r.below(size))
    return j,sorted(selected)

def xor(parts):
    out=bytearray(256)
    for p in parts:
        assert len(p)==256
        for i,b in enumerate(p): out[i]^=b
    return bytes(out)

def sample_symbol(b,j):
    # Synthetic deterministic bytes: not a real record/RaptorQ payload.
    return b''.join(sha(b'VQ-test-only'+struct.pack('>III',b,j,k)) for k in range(8))

def packet(mid,eid,payload):
    assert len(mid)==32 and len(payload)==256
    data=b'VQ\x03\x03'+mid+u64(eid)+payload
    assert len(data)==300
    return data+struct.pack('>I',crc32c(data))

def split(B,h,v,d):
    return (B+h+v+d,B-h+v-d,B+h-v-d,B-h-v+d)

def generate():
    mid=sha(manifest(b'VORQALUX research fixture','research.bin'))
    cases=[]
    for C,K,eid in [(1,1024,0),(33,1025,0),(33,1025,19),(40960,1026,20),(40960,1026,41),(40961,1027,61),(409600,1027,2**40+20)]:
        j,blocks=mapping(mid,eid,C,K)
        assert len(blocks)==len(set(blocks)) and all(0<=b<C for b in blocks) and 0<=j<K
        Y=xor(sample_symbol(b,j) for b in blocks)
        restored=xor([Y]+[sample_symbol(b,j) for b in blocks[1:]])
        assert restored==sample_symbol(blocks[0],j)
        wire=packet(mid,eid,Y)
        assert struct.unpack('>I',wire[-4:])[0]==crc32c(wire[:-4])
        bad=bytearray(wire); bad[60]^=1
        assert crc32c(bad[:-4])!=struct.unpack('>I',bad[-4:])[0]
        cases.append(dict(C=C,K=K,equation_id=eid,stripe=j,blocks=blocks,payload_sha256=sha(Y).hex(),packet_hex=wire.hex()))
    # Exact integer luminance in thousandths. Each parent preserves its mean.
    # 2^16 sign combinations including B, first and second stages.
    lo,hi=1000,0
    for bits in itertools.product((-1,1),repeat=16):
        B=500+200*bits[0]
        parents=split(B,*(55*x for x in bits[1:4]))
        assert sum(parents)==4*B
        leaves=[]
        for q,p in enumerate(parents):
            children=split(p,*(25*x for x in bits[4+3*q:7+3*q]))
            assert sum(children)==4*p
            leaves.extend(children)
        assert sum(leaves)==16*B
        lo=min(lo,min(leaves)); hi=max(hi,max(leaves))
    assert (lo,hi)==(60,940)
    # Balanced temporal detail on two slots, but instantaneous values differ.
    temporal=[430,370]; assert sum(temporal)==800
    prob=[]
    for C,m,d in [(10000,100,1),(10000,100,100),(10000,100,128),(10000,1000,10)]:
        p=m*math.comb(C-m,d-1)/math.comb(C,d)
        prob.append(dict(C=C,missing=m,degree=d,probability=round(p,12)))
    return dict(research_version='0.2',manifest_id=mid.hex(),cases=cases,haar_recursive=dict(states=65536,min_milli=lo,max_milli=hi),temporal_example_milli=temporal,ideal_single_unknown_probability=prob)

def main():
    p=argparse.ArgumentParser(); g=p.add_mutually_exclusive_group(required=True); g.add_argument('--check',action='store_true'); g.add_argument('--write',action='store_true'); args=p.parse_args()
    s=json.dumps(generate(),indent=2)+'\n'
    if args.write: FIXTURE.write_text(s,encoding='utf-8'); print('WROTE',FIXTURE)
    else:
        assert FIXTURE.read_text(encoding='utf-8')==s
        print('PASS: E3 mapping, XOR recovery, CRC corruption, 65536 Haar states, ideal probability fixtures.')
if __name__=='__main__': main()
