#!/usr/bin/env python3
"""Independent VORQALUX V1 fixture generator, standard library only.
NOT a complete transmitter/receiver. No hardware or network access.
"""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import struct
import unicodedata

CHUNK = 262144
FIXTURE = Path(__file__).parent / 'fixtures' / 'v1.json'
sha = lambda b: hashlib.sha256(b).digest()
u32 = lambda n: struct.pack('>I', n)

def crc32c(data):
    crc = 0xffffffff
    for b in data:
        crc ^= b
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82f63b78 if crc & 1 else 0)
    return crc ^ 0xffffffff

def mul(a,b):
    r=0
    while b:
        if b&1: r ^= a
        b >>= 1
        a <<= 1
        if a&256: a ^= 0x11d
    return r

def pow_alpha(n):
    a=1
    for _ in range(n): a=mul(a,2)
    return a

def gen_poly():
    p=[1]
    for i in range(36):
        q=[0]*(len(p)+1)
        for j,c in enumerate(p):
            q[j]^=c
            q[j+1]^=mul(c,pow_alpha(i))
        p=q
    return p

def rs_encode(msg):
    assert len(msg)==60
    g=gen_poly()
    v=list(msg)+[0]*36
    for i in range(len(msg)):
        c=v[i]
        if c:
            for j,gc in enumerate(g): v[i+j]^=mul(c,gc)
    return msg+bytes(v[-36:])

def syndromes(code):
    out=[]
    for i in range(36):
        x=pow_alpha(i); s=0
        for c in code: s=mul(s,x)^c
        out.append(s)
    return bytes(out)

def tree(data):
    chunks=[data[i:i+CHUNK] for i in range(0,len(data),CHUNK)] or [b'']
    c=len(chunks); n=1<<(c-1).bit_length()
    leaves=[sha(b'\x00'+u32(i)+u32(len(x))+x) for i,x in enumerate(chunks)]
    leaves += [sha(b'\x02'+u32(i)) for i in range(c,n)]
    levels=[leaves]
    while len(levels[-1])>1:
        l=levels[-1]
        levels.append([sha(b'\x01'+l[i]+l[i+1]) for i in range(0,len(l),2)])
    return chunks,levels

def proof(levels,i):
    result=[]
    for l in levels[:-1]:
        result.append(l[i^1]); i>>=1
    return result

def verify(data,i,p,root):
    h=sha(b'\x00'+u32(i)+u32(len(data))+data)
    for sibling in p:
        h=sha(b'\x01'+(sibling+h if i&1 else h+sibling)); i>>=1
    return h==root

def manifest(data,name):
    name=unicodedata.normalize('NFC',name).encode('utf-8'); assert len(name)<=128
    chunks,levels=tree(data)
    m=(b'VORQALUX'+bytes([1,1,0,0])+struct.pack('>QIHI',len(data),CHUNK,256,len(chunks))
       +sha(data)+levels[-1][0]+struct.pack('>H',len(name))+name.ljust(128,b'\0')+bytes(32))
    assert len(m)==256
    return m

def packet(tag,typ,block,esi,frag,payload):
    assert len(tag)==8 and len(payload)==32 and 0<=esi<1<<24 and 0<=frag<8
    if typ==0: assert block==0xffffffff and esi==0
    if typ==1: assert block<0xffffffff
    if typ==2: assert block==0xffffffff and esi==0 and frag==0 and payload==bytes(32)
    assert typ in (0,1,2)
    head=b'VQ'+bytes([1,typ])+tag+u32(block)+esi.to_bytes(3,'big')+bytes([frag,0 if typ==2 else 32,0,0,0])
    m=head+payload
    assert len(m)==56
    return m+u32(crc32c(m))

def haar(bits):
    # integer thousandths of linear luminance; exactly representable
    b=700 if bits[0] else 300
    h,v,d=[55 if x else -55 for x in bits[1:]]
    p=[b+h+v+d,b-h+v-d,b+h-v-d,b-h-v+d]
    q=[sum(p),p[0]-p[1]+p[2]-p[3],p[0]+p[1]-p[2]-p[3],p[0]-p[1]-p[2]+p[3]]
    assert [x//4 for x in q]==[b,h,v,d] and all(x%4==0 for x in q)
    assert min(p)>=135 and max(p)<=865
    return {'bits':''.join(map(str,bits)),'linear_milli':p,'coeff_milli':[b,h,v,d]}

def generate():
    assert crc32c(b'123456789')==0xe3069283
    data=b'VORQALUX fixture\n'
    m=manifest(data,'fixture.bin'); tag=sha(m)[:8]
    mp=packet(tag,0,0xffffffff,0,0,m[:32]); dp=packet(tag,1,0,0,0,data.ljust(32,b'\0'))
    ip=packet(tag,2,0xffffffff,0,0,bytes(32))
    packets={}
    for n,msg in [('manifest_fragment_0',mp),('data_fragment_0',dp),('idle',ip)]:
        code=rs_encode(msg); assert syndromes(code)==bytes(36)
        bad=bytearray(code); bad[0]^=1; assert syndromes(bad)!=bytes(36)
        packets[n]={'message_hex':msg.hex(),'rs96_hex':code.hex(),'crc32c_hex':msg[-4:].hex()}
    # Three leaves exercise padding and odd/even branches.
    large=bytes(range(256))*(2*CHUNK//256)+b'end'
    chunks,levels=tree(large); root=levels[-1][0]
    ps=[]
    for i,c in enumerate(chunks):
        p=proof(levels,i); assert verify(c,i,p,root); assert not verify(c+b'x',i,p,root)
        ps.append({'index':i,'length':len(c),'leaf_hex':levels[0][i].hex(),'proof_hex':[x.hex() for x in p]})
    return {'wire_version':1,'crc32c_123456789':'e3069283','small_file_hex':data.hex(),
            'manifest_hex':m.hex(),'manifest_id_hex':sha(m).hex(),'manifest_tag_hex':tag.hex(),
            'empty_manifest_hex':manifest(b'','empty.bin').hex(),'packets':packets,
            'merkle_three_chunks':{'data_recipe':'bytes(range(256)) repeated 2048 times, then ASCII end','root_hex':root.hex(),'proofs':ps},
            'haar':[haar(bits) for bits in itertools.product((0,1),repeat=4)]}

def main():
    p=argparse.ArgumentParser(); g=p.add_mutually_exclusive_group(required=True); g.add_argument('--write',action='store_true'); g.add_argument('--check',action='store_true'); args=p.parse_args()
    text=json.dumps(generate(),indent=2,ensure_ascii=False)+'\n'
    if args.write:
        FIXTURE.parent.mkdir(exist_ok=True); FIXTURE.write_text(text,encoding='utf-8'); print('WROTE',FIXTURE)
    else:
        assert FIXTURE.read_text(encoding='utf-8')==text,'fixture mismatch'
        print('PASS: CRC32C, RS encode/syndromes, manifest, Merkle proofs, all 16 Haar states; fixture bytes match.')
if __name__=='__main__': main()
