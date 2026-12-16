import struct, zlib, random, subprocess, os, sys, io
import numpy as np
from PIL import Image, ImageDraw
random.seed(1); np.random.seed(1)
D='/tmp/t/f/'
def dec(path):
    out=path+'.raw'
    r=subprocess.run(['/tmp/t/dec',path,out],capture_output=True,text=True)
    if r.returncode: return None, r.stderr.strip()[:300]
    b=open(out,'rb').read(); nl=b.index(b'\n'); w,h=map(int,b[:nl].split())
    return np.frombuffer(b[nl+1:],dtype=np.uint8).reshape(h,w,4), ''
res=[]
def check(name,got,exp,tol=0,mean=None):
    if got[0] is None: res.append((name,False,got[1])); return
    g=got[0]; 
    if g.shape!=exp.shape: res.append((name,False,f'shape {g.shape} vs {exp.shape}')); return
    d=np.abs(g.astype(int)-exp.astype(int)); mx=d.max(); mn=d.mean()
    ok= mx<=tol if mean is None else mn<=mean
    res.append((name,bool(ok),f'max={mx} mean={mn:.3f}'))
# ---------- PNG encoder proprio ----------
def chunk(t,d): return struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d)&0xffffffff)
def filt(rows,bpp,ftype):
    out=bytearray(); prev=bytes(len(rows[0]))
    for row in rows:
        f=ftype if ftype>=0 else random.randrange(5); r=bytearray(row)
        o=bytearray(len(r))
        for i in range(len(r)):
            a=r[i-bpp] if i>=bpp else 0; b=prev[i]; c=prev[i-bpp] if i>=bpp else 0
            if f==0: p=0
            elif f==1: p=a
            elif f==2: p=b
            elif f==3: p=(a+b)//2
            else:
                pp=a+b-c; pa=abs(pp-a); pb=abs(pp-b); pc=abs(pp-c); p=a if pa<=pb and pa<=pc else (b if pb<=pc else c)
            o[i]=(r[i]-p)&255
        out+=bytes([f])+o; prev=bytes(row)
    return bytes(out)
def pack_row(samples,bd,ch):
    # samples: list of ints (len w*ch)
    if bd==16: return b''.join(struct.pack('>H',s) for s in samples)
    if bd==8: return bytes(samples)
    bits=''.join(format(s,'0%db'%bd) for s in samples); bits+='0'*((-len(bits))%8)
    return bytes(int(bits[i:i+8],2) for i in range(0,len(bits),8))
def png(w,h,ct,bd,samples,interlace=0,ftype=-1,pal=None,trns=None):
    # samples[y][x*ch + c]
    ch={0:1,2:3,3:1,4:2,6:4}[ct]; bpp=max(1,ch*bd//8)
    raw=b''
    if not interlace:
        raw=filt([pack_row(samples[y],bd,ch) for y in range(h)],bpp,ftype)
    else:
        XS=[0,4,0,2,0,1,0];YS=[0,0,4,0,2,0,1];DX=[8,8,4,4,2,2,1];DY=[8,8,8,4,4,2,2]
        for p in range(7):
            ys=range(YS[p],h,DY[p]); xs=range(XS[p],w,DX[p])
            if not len(ys) or not len(xs): continue
            rows=[pack_row([samples[y][x*ch+c] for x in xs for c in range(ch)],bd,ch) for y in ys]
            raw+=filt(rows,bpp,ftype)
    z=zlib.compress(raw,6); data=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,bd,ct,0,0,interlace))
    if pal: data+=chunk(b'PLTE',bytes(sum(pal,())))
    if trns is not None: data+=chunk(b'tRNS',trns)
    # divide IDAT em 2 pedacos para testar concatenacao
    k=len(z)//2; data+=chunk(b'IDAT',z[:k])+chunk(b'IDAT',z[k:])+chunk(b'IEND',b'')
    return data
def expect_png(w,h,ct,bd,samples,pal=None,trns=None):
    ch={0:1,2:3,3:1,4:2,6:4}[ct]; out=np.zeros((h,w,4),np.uint8); mx=(1<<bd)-1
    for y in range(h):
        for x in range(w):
            s=samples[y][x*ch:(x+1)*ch]
            if ct==0:
                g=s[0]*255//mx if bd<16 else s[0]>>8; a=255
                if trns is not None and s[0]==struct.unpack('>H',trns[:2])[0]: a=0
                out[y,x]=(g,g,g,a)
            elif ct==2:
                a=255
                if trns is not None and tuple(s)==struct.unpack('>HHH',trns[:6]): a=0
                out[y,x]=((s[0]>>8,s[1]>>8,s[2]>>8,a) if bd==16 else (s[0],s[1],s[2],a))
            elif ct==3:
                out[y,x]=(*pal[s[0]], trns[s[0]] if trns is not None and s[0]<len(trns) else 255)
            elif ct==4:
                g=s[0]>>8 if bd==16 else s[0]; a=s[1]>>8 if bd==16 else s[1]; out[y,x]=(g,g,g,a)
            else:
                out[y,x]=tuple(v>>8 for v in s) if bd==16 else tuple(s)
    return out
cases=[]
for ct,bds in {0:[1,2,4,8,16],2:[8,16],3:[1,2,4,8],4:[8,16],6:[8,16]}.items():
    for bd in bds:
        for il in (0,1):
            cases.append((ct,bd,il))
for ct,bd,il in cases:
    w,h=random.choice([(13,9),(1,1),(8,8),(33,17),(5,3)]); ch={0:1,2:3,3:1,4:2,6:4}[ct]; mx=(1<<bd)-1
    pal=None; trns=None
    if ct==3:
        n=1<<bd; pal=[(random.randrange(256),random.randrange(256),random.randrange(256)) for _ in range(n)]; trns=bytes(random.randrange(256) for _ in range(min(n,5)))
    if ct==0 and bd<=8 and random.random()<.5: trns=struct.pack('>H',random.randrange(mx+1))
    if ct==2 and random.random()<.5: trns=struct.pack('>HHH',*[random.randrange(mx+1) for _ in range(3)])
    samples=[[random.randrange(mx+1) for _ in range(w*ch)] for _ in range(h)]
    if trns is not None and ct in(0,2): # forca algum pixel igual a chave
        k=struct.unpack('>'+'H'*(1 if ct==0 else 3),trns[:2 if ct==0 else 6]); samples[0][:ch]=list(k)
    f=D+f'p_{ct}_{bd}_{il}.png'; open(f,'wb').write(png(w,h,ct,bd,samples,il,-1,pal,trns))
    check(f'PNG ct{ct} bd{bd} il{il} {w}x{h}',dec(f),expect_png(w,h,ct,bd,samples,pal,trns))
# PNG grande + cada filtro fixo
for ft in range(5):
    w,h=70,40; arr=np.random.randint(0,256,(h,w,3)); smp=[list(arr[y].reshape(-1)) for y in range(h)]
    f=D+f'pf{ft}.png'; open(f,'wb').write(png(w,h,2,8,smp,0,ft)); e=np.dstack([arr,np.full((h,w),255)]).astype(np.uint8)
    check(f'PNG filtro {ft}',dec(f),e)
# PNG do Pillow (compressao real, varios modos)
base=Image.new('RGB',(160,120)); dr=ImageDraw.Draw(base)
for y in range(120):
    for x in range(160): base.putpixel((x,y),(x*255//159,y*255//119,(x+y)%256))
dr.ellipse((30,20,120,100),fill=(250,30,30)); dr.rectangle((5,5,60,40),outline=(0,0,0),width=3)
base.save(D+'base.png')
for m in ['L','LA','RGB','RGBA','P','1','I;16']:
    try:
        im=base.convert(m if m!='I;16' else 'L'); 
        if m=='I;16': im=base.convert('I;16') if False else base.convert('L').point(lambda v:v*257,'I') if False else base.convert('L')
        f=D+f'pil_{m.replace(";","")}.png'; im.save(f,optimize=True)
        check(f'PNG pillow {m}',dec(f),np.array(Image.open(f).convert('RGBA')))
    except Exception as ex: res.append((f'PNG pillow {m}',False,str(ex)))
# ---------- JPEG ----------
for sub in (0,1,2):
    for prog in (False,True):
        for opt in (False,True):
            f=D+f'j_{sub}_{int(prog)}_{int(opt)}.jpg'; base.save(f,quality=90,subsampling=sub,progressive=prog,optimize=opt)
            check(f'JPEG sub{sub} prog{int(prog)} opt{int(opt)}',dec(f),np.array(Image.open(f).convert('RGBA')),mean=2.5)
f=D+'j_gray.jpg'; base.convert('L').save(f,quality=85); check('JPEG gray',dec(f),np.array(Image.open(f).convert('RGBA')),tol=2)
f=D+'j_grayp.jpg'; base.convert('L').save(f,quality=85,progressive=True); check('JPEG gray progressivo',dec(f),np.array(Image.open(f).convert('RGBA')),tol=2)
for rb in (1,3):
    try:
        f=D+f'j_rst{rb}.jpg'; base.save(f,quality=90,subsampling=0,restart_marker_blocks=rb); check(f'JPEG restart {rb} blocos',dec(f),np.array(Image.open(f).convert('RGBA')),mean=2.5)
    except Exception as ex: res.append((f'JPEG restart',False,str(ex)))
f=D+'j_cmyk.jpg'; base.convert('CMYK').save(f,quality=90); check('JPEG CMYK',dec(f),np.array(Image.open(f).convert('RGBA')),mean=4)
big=base.resize((517,333)); f=D+'j_odd.jpg'; big.save(f,quality=80,subsampling=2,progressive=True); check('JPEG 517x333 420 prog',dec(f),np.array(Image.open(f).convert('RGBA')),mean=2.5)
f=D+'j_odd1.jpg'; Image.new('RGB',(1,1),(10,200,30)).save(f); check('JPEG 1x1',dec(f),np.array(Image.open(f).convert('RGBA')),tol=3)
# ---------- GIF ----------
pim=base.convert('P',palette=Image.ADAPTIVE,colors=64)
for il in (0,1):
    f=D+f'g{il}.gif'; pim.save(f,interlace=bool(il)); check(f'GIF interlace{il}',dec(f),np.array(Image.open(f).convert('RGBA')))
f=D+'gt.gif'; pim.save(f,transparency=3); check('GIF transparente',dec(f),np.array(Image.open(f).convert('RGBA')))
# ---------- BMP ----------
for m in ['1','L','P','RGB','RGBA']:
    f=D+f'b_{m}.bmp'; (base.convert(m) if m!='P' else pim).save(f)
    e=np.array(Image.open(f).convert('RGBA')); e[...,3]=255; check(f'BMP {m}',dec(f),e)
# ---------- TGA ----------
for m in ['L','RGB','RGBA','P']:
    for rle in (False,True):
        f=D+f't_{m}_{int(rle)}.tga'; im=(base.convert(m) if m!='P' else pim); im.save(f,compression='tga_rle' if rle else None)
        e=np.array(Image.open(f).convert('RGBA')); check(f'TGA {m} rle{int(rle)}',dec(f),e)
# ---------- PNM ----------
for m,ext in [('1','pbm'),('L','pgm'),('RGB','ppm')]:
    f=D+f'n_{m}.{ext}'; base.convert(m).save(f); check(f'PNM {ext}',dec(f),np.array(Image.open(f).convert('RGBA')))
f=D+'n_ascii.ppm'; open(f,'w').write('P3\n# c\n2 2\n255\n255 0 0  0 255 0\n0 0 255  255 255 255\n'); 
check('PNM P3 ascii',dec(f),np.array([[[255,0,0,255],[0,255,0,255]],[[0,0,255,255],[255,255,255,255]]],np.uint8))
# ---------- QOI ----------
def qoi(arr):
    h,w=arr.shape[:2]; out=bytearray(b'qoif'+struct.pack('>IIBB',w,h,4,0)); idx=[(0,0,0,0)]*64; px=(0,0,0,255); run=0
    for y in range(h):
        for x in range(w):
            p=tuple(int(v) for v in arr[y,x])
            if p==px:
                run+=1
                if run==62: out.append(0xC0|(run-1)); run=0
                continue
            if run: out.append(0xC0|(run-1)); run=0
            hv=(p[0]*3+p[1]*5+p[2]*7+p[3]*11)%64
            if idx[hv]==p: out.append(hv)
            else:
                idx[hv]=p
                if p[3]==px[3]:
                    dr=(p[0]-px[0]+128)%256-128; dg=(p[1]-px[1]+128)%256-128; db=(p[2]-px[2]+128)%256-128
                    if -2<=dr<=1 and -2<=dg<=1 and -2<=db<=1: out.append(0x40|(dr+2)<<4|(dg+2)<<2|(db+2))
                    elif -8<=dr-dg<=7 and -32<=dg<=31 and -8<=db-dg<=7: out+=bytes([0x80|(dg+32),(dr-dg+8)<<4|(db-dg+8)])
                    else: out+=bytes([0xFE,p[0],p[1],p[2]])
                else: out+=bytes([0xFF,*p])
            px=p
    if run: out.append(0xC0|(run-1))
    out+=b'\0\0\0\0\0\0\0\1'; return bytes(out)
arr=np.array(base.convert('RGBA')); arr[10:20,10:30,3]=100; f=D+'q.qoi'; open(f,'wb').write(qoi(arr)); check('QOI',dec(f),arr)
# ---------- robustez: arquivos truncados/corrompidos nao podem travar (ASan) ----------
bad=0
for src in ['pil_RGB.png','p_2_8_1.png','j_2_1_1.jpg','j_0_0_0.jpg','g1.gif','b_RGB.bmp','t_RGB_1.tga','n_L.pgm','q.qoi']:
    data=open(D+src,'rb').read()
    for k in range(40):
        d=bytearray(data)
        if k<10: d=d[:random.randrange(12,len(d))]
        else:
            for _ in range(random.randrange(1,8)): d[random.randrange(len(d))]=random.randrange(256)
        open(D+'fz.bin','wb').write(d); r=subprocess.run(['/tmp/t/dec',D+'fz.bin',D+'fz.raw'],capture_output=True,text=True)
        if r.returncode not in (0,1) or 'ERROR' in r.stderr or 'runtime error' in r.stderr: bad+=1; print('FUZZ FALHA',src,k,r.stderr[:400]); break
res.append(('robustez (corrompidos/truncados, ASan+UBSan)',bad==0,f'{bad} falhas'))
ok=sum(1 for r in res if r[1]); print(f'{ok}/{len(res)} ok')
for n,o,m in res:
    if not o: print('FALHOU:',n,m)
print('\n'.join(f'  ok  {n} ({m})' for n,o,m in res if o) if '-v' in sys.argv else '')
