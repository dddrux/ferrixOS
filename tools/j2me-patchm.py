import struct,sys,zipfile,shutil
def parse(d):
    n=struct.unpack('>H',d[8:10])[0]; i=10; cp=[None]*n; k=1
    while k<n:
        t=d[i]
        if t==1: l=struct.unpack('>H',d[i+1:i+3])[0]; cp[k]=d[i+3:i+3+l].decode('latin1'); i+=3+l
        elif t in(3,4,9,10,11,12,18): i+=5
        elif t in(5,6): i+=9; k+=1
        elif t in(7,8,16): i+=3
        elif t==15: i+=4
        else: raise Exception(t)
        k+=1
    i+=6; ni=struct.unpack('>H',d[i:i+2])[0]; i+=2+2*ni
    nf=struct.unpack('>H',d[i:i+2])[0]; i+=2
    for _ in range(nf):
        na=struct.unpack('>H',d[i+6:i+8])[0]; i+=8
        for _ in range(na): i+=6+struct.unpack('>I',d[i+2:i+6])[0]
    nm=struct.unpack('>H',d[i:i+2])[0]; i+=2; out={}
    for _ in range(nm):
        nme,dsc,na=struct.unpack('>HHH',d[i+2:i+8]); i+=8
        for _ in range(na):
            an,al=struct.unpack('>HI',d[i:i+6])
            if cp[an]=='Code': out[(cp[nme],cp[dsc])]=(i+6+8,struct.unpack('>I',d[i+6+4:i+6+8])[0])
            i+=6+al
    return out
def patch(jar,out,edits):  # edits: {classe:{(nome,desc):bytes}}
    zi=zipfile.ZipFile(jar); zo=zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED)
    for it in zi.infolist():
        d=zi.read(it.filename)
        c=it.filename[:-6]
        if it.filename.endswith('.class') and c in edits:
            m=parse(d); d=bytearray(d)
            for k,b in edits[c].items():
                off,ln=m[k]; assert len(b)<=ln; d[off:off+len(b)]=b
            d=bytes(d)
        zo.writestr(it,d)
    zo.close()
if __name__=='__main__':
    patch(sys.argv[1],sys.argv[2],{'s':{('a','([I[IIIIZZ)[I'):bytes([0x2a,0xb0])}})
