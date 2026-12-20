#!/usr/bin/env python3
"""Gera M, W, R, G, C (.class) e midlet.jar (sem javac) para os testes de MIDlet/Thread. Uso: python3 gerar.py"""
import struct, zipfile
class Pool:
    def __init__(s): s.e=[]; s.m={}
    def add(s,k,b):
        if (k) not in s.m: s.e.append(b); s.m[k]=len(s.e)
        return s.m[k]
    def utf8(s,t): d=t.encode(); return s.add(('u',t),b'\x01'+struct.pack('>H',len(d))+d)
    def cls(s,n): return s.add(('c',n),b'\x07'+struct.pack('>H',s.utf8(n)))
    def nt(s,n,d): return s.add(('nt',n,d),b'\x0c'+struct.pack('>HH',s.utf8(n),s.utf8(d)))
    def ref(s,tag,c,n,d): return s.add((tag,c,n,d),bytes([tag])+struct.pack('>HH',s.cls(c),s.nt(n,d)))
    def str(s,t): return s.add(('s',t),b'\x08'+struct.pack('>H',s.utf8(t)))
    def inteiro(s,v): return s.add(('i',v),b'\x03'+struct.pack('>i',v))
    def campo(s,*a): return s.ref(9,*a)
    def met(s,*a): return s.ref(10,*a)
def asm(p,prog):
    # prog: lista de ('op',byte,args...) / ('lbl',nome) / ('j',byte,nome)
    pos=0; lab={}
    def tam(i): return 3 if i[0] in('j','u16') else 1+len(i[2:]) if i[0]=='op' else 0
    for i in prog:
        if i[0]=='lbl': lab[i[1]]=pos
        else: pos+=tam(i)
    out=b''; pos=0
    for i in prog:
        if i[0]=='lbl': continue
        if i[0]=='op': out+=bytes([i[1]])+bytes(i[2:])
        elif i[0]=='u16': out+=bytes([i[1]])+struct.pack('>H',i[2])
        elif i[0]=='j': out+=bytes([i[1]])+struct.pack('>h',lab[i[2]]-pos)
        pos+=tam(i)
    return out
def classe(nome,super_,campos,metodos,interfaces=()):
    p=Pool(); este=p.cls(nome); sup=p.cls(super_); itf=[p.cls(x) for x in interfaces]
    cs=b''.join(struct.pack('>HHHH',acc,p.utf8(n),p.utf8(d),0) for acc,n,d in campos)
    ms=b''
    for acc,n,d,ms_,ml,prog in metodos:
        code=asm(p,prog(p)); attr=struct.pack('>HHI',ms_,ml,len(code))+code+struct.pack('>HH',0,0)
        ms+=struct.pack('>HHHH',acc,p.utf8(n),p.utf8(d),1)+struct.pack('>HI',p.utf8('Code'),len(attr))+attr
    pool=b''.join(p.e)
    return b'\xca\xfe\xba\xbe'+struct.pack('>HHH',0,46,len(p.e)+1)+pool+struct.pack('>HHHH',0x21,este,sup,len(itf))+b''.join(struct.pack('>H',x) for x in itf)+struct.pack('>H',len(campos))+cs+struct.pack('>H',len(metodos))+ms+struct.pack('>H',0)
def op(*b): return ('op',)+tuple(b)
MID='javax/microedition/midlet/MIDlet'
M=classe('M',MID,[(9,'est','I')],[
 (1,'<init>','()V',1,1,lambda p:[op(0x2a),('u16',0xb7,p.met(MID,'<init>','()V')),op(0xb1)]),
 (1,'startApp','()V',2,1,lambda p:[op(4),('u16',0xb3,p.campo('M','est','I')),('u16',0xbb,p.cls('W')),op(0x59),('u16',0xb7,p.met('W','<init>','()V')),('u16',0xb6,p.met('W','start','()V')),op(0xb1)]),
 (1,'pauseApp','()V',1,1,lambda p:[op(5),('u16',0xb3,p.campo('M','est','I')),op(0xb1)]),
 (1,'destroyApp','(Z)V',1,2,lambda p:[op(6),('u16',0xb3,p.campo('M','est','I')),op(0x2a),('u16',0xb6,p.met('M','notifyDestroyed','()V')),op(0xb1)]),
 (9,'est','()I',1,0,lambda p:[('u16',0xb2,p.campo('M','est','I')),op(0xac)]),
])
W=classe('W','java/lang/Thread',[(9,'n','I')],[
 (1,'<init>','()V',1,1,lambda p:[op(0x2a),('u16',0xb7,p.met('java/lang/Thread','<init>','()V')),op(0xb1)]),
 (1,'run','()V',4,2,lambda p:[op(3),op(0x3c),('lbl','L'),op(0x1b),op(6),('j',0xa2,'E'),
   ('u16',0xb2,p.campo('W','n','I')),op(4),op(0x60),('u16',0xb3,p.campo('W','n','I')),
   op(0x10,10),op(0x85),('u16',0xb8,p.met('java/lang/Thread','sleep','(J)V')),op(0x84,1,1),('j',0xa7,'L'),('lbl','E'),op(0xb1)]),
 (9,'n','()I',1,0,lambda p:[('u16',0xb2,p.campo('W','n','I')),op(0xac)]),
])
R=classe('R','java/lang/Object',[(9,'r','I')],[
 (1,'<init>','()V',1,1,lambda p:[op(0x2a),('u16',0xb7,p.met('java/lang/Object','<init>','()V')),op(0xb1)]),
 (1,'run','()V',2,1,lambda p:[('u16',0xb2,p.campo('R','r','I')),op(4),op(0x60),('u16',0xb3,p.campo('R','r','I')),op(0xb1)]),
 (9,'r','()I',1,0,lambda p:[('u16',0xb2,p.campo('R','r','I')),op(0xac)]),
],['java/lang/Runnable'])
LC='javax/microedition/lcdui/'
def ldc(i): return ('op',0x12,i)
G=classe('G',MID,[],[
 (1,'<init>','()V',1,1,lambda p:[op(0x2a),('u16',0xb7,p.met(MID,'<init>','()V')),op(0xb1)]),
 (1,'startApp','()V',3,2,lambda p:[('u16',0xbb,p.cls('C')),op(0x59),('u16',0xb7,p.met('C','<init>','()V')),op(0x4c),
   op(0x2a),('u16',0xb8,p.met(LC+'Display','getDisplay','(Ljavax/microedition/midlet/MIDlet;)Ljavax/microedition/lcdui/Display;')),op(0x2b),
   ('u16',0xb6,p.met(LC+'Display','setCurrent','(Ljavax/microedition/lcdui/Displayable;)V')),op(0xb1)]),
 (1,'pauseApp','()V',0,1,lambda p:[op(0xb1)]),
 (1,'destroyApp','(Z)V',0,2,lambda p:[op(0xb1)]),
])
C=classe('C',LC+'Canvas',[(9,'tecla','I'),(9,'cmd','I')],[
 (1,'<init>','()V',6,1,lambda p:[op(0x2a),('u16',0xb7,p.met(LC+'Canvas','<init>','()V')),
   op(0x2a),('u16',0xbb,p.cls(LC+'Command')),op(0x59),ldc(p.str('Sair')),op(0x10,7),op(4),('u16',0xb7,p.met(LC+'Command','<init>','(Ljava/lang/String;II)V')),
   ('u16',0xb6,p.met('C','addCommand','(Ljavax/microedition/lcdui/Command;)V')),
   op(0x2a),op(0x2a),('u16',0xb6,p.met('C','setCommandListener','(Ljavax/microedition/lcdui/CommandListener;)V')),op(0xb1)]),
 (4,'paint','(Ljavax/microedition/lcdui/Graphics;)V',6,2,lambda p:[
   op(0x2b),ldc(p.inteiro(0xFF0000)),('u16',0xb6,p.met(LC+'Graphics','setColor','(I)V')),
   op(0x2b),op(5),op(5),op(0x10,10),op(8),('u16',0xb6,p.met(LC+'Graphics','fillRect','(IIII)V')),
   op(0x2b),ldc(p.inteiro(0x00FF00)),('u16',0xb6,p.met(LC+'Graphics','setColor','(I)V')),
   op(0x2b),ldc(p.str('Hi')),op(3),op(0x10,20),op(0x10,20),('u16',0xb6,p.met(LC+'Graphics','drawString','(Ljava/lang/String;III)V')),op(0xb1)]),
 (4,'keyPressed','(I)V',1,2,lambda p:[op(0x1b),('u16',0xb3,p.campo('C','tecla','I')),op(0x2a),('u16',0xb6,p.met('C','repaint','()V')),op(0xb1)]),
 (1,'commandAction','(Ljavax/microedition/lcdui/Command;Ljavax/microedition/lcdui/Displayable;)V',2,3,lambda p:[
   ('u16',0xb2,p.campo('C','cmd','I')),op(4),op(0x60),('u16',0xb3,p.campo('C','cmd','I')),op(0xb1)]),
 (9,'tecla','()I',1,0,lambda p:[('u16',0xb2,p.campo('C','tecla','I')),op(0xac)]),
 (9,'cmd','()I',1,0,lambda p:[('u16',0xb2,p.campo('C','cmd','I')),op(0xac)]),
],[LC+'CommandListener'])
for n,d in(('M',M),('W',W),('R',R),('G',G),('C',C)): open(n+'.class','wb').write(d)
mf="Manifest-Version: 1.0\r\nMIDlet-1: Teste, , M\r\nMIDlet-2: Canvas, , G\r\nMIDlet-Name: Teste\r\nMIDlet-Vendor: Ferrix\r\nMIDlet-Version: 1.0.0\r\n\r\n"
with zipfile.ZipFile('midlet.jar','w',zipfile.ZIP_STORED) as z:
    z.writestr('META-INF/MANIFEST.MF',mf)
    for n,d in(('M',M),('W',W),('R',R),('G',G),('C',C)): z.writestr(n+'.class',d)

# ---- patch 6: recursos do jar, PNG e RMS (recursos.jar, MIDlet P) ----
import zlib
def png(w,h,tipo,prof,linhas,filtros,plte=None,trns=None):
    def ch(t,d): c=t+d; return struct.pack('>I',len(d))+c+struct.pack('>I',zlib.crc32(c)&0xffffffff)
    bpp=max(1,{0:1,2:3,3:1,4:2,6:4}[tipo]*prof//8); raw=b''; ant=bytes(len(linhas[0]))
    for r,f in zip(linhas,filtros):
        out=bytearray()
        for i,x in enumerate(r):
            a=r[i-bpp] if i>=bpp else 0; b=ant[i]; c=ant[i-bpp] if i>=bpp else 0
            if f==0: p=0
            elif f==1: p=a
            elif f==2: p=b
            elif f==3: p=(a+b)//2
            else:
                q=a+b-c; pa,pb,pc=abs(q-a),abs(q-b),abs(q-c); p=a if pa<=pb and pa<=pc else b if pb<=pc else c
            out.append((x-p)&255)
        raw+=bytes([f])+bytes(out); ant=r
    d=b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',w,h,prof,tipo,0,0,0))
    if plte: d+=ch(b'PLTE',plte)
    if trns: d+=ch(b'tRNS',trns)
    return d+ch(b'IDAT',zlib.compress(raw))+ch(b'IEND',b'')
# 4x4 RGBA: r=x*60 g=y*60 b=100 a=255-x*50, filtros 1,2,3,4 (um por linha)
rgba=png(4,4,6,8,[bytes(v for x in range(4) for v in (x*60,y*60,100,255-x*50)) for y in range(4)],[1,2,3,4])
# paleta 4 bits 5x2 (vermelho, verde a=128, azul): linhas de indices 0 1 2 1 0 / 2 2 0 0 1
def nib(v): v=v+[0]*(len(v)%2); return bytes(v[i]<<4|v[i+1] for i in range(0,len(v),2))
pal4=png(5,2,3,4,[nib([0,1,2,1,0]),nib([2,2,0,0,1])],[0,1],plte=bytes([255,0,0,0,255,0,0,0,255]),trns=bytes([255,128]))
# cinza 1 bit 9x1: 1 0 1 1 0 0 1 0 1
bits=[1,0,1,1,0,0,1,0,1]; bits+= [0]*(16-len(bits)); gray1=png(9,1,0,1,[bytes(sum(bits[i*8+j]<<(7-j) for j in range(8)) for i in range(2))],[0])
for n,d in(('rgba4.png',rgba),('pal4.png',pal4),('gray1.png',gray1)): open(n,'wb').write(d)
LCI='javax/microedition/lcdui/Image'; RSN='javax/microedition/rms/RecordStore'; IS='java/io/InputStream'
def st(p,n): return ('u16',0xb3,p.campo('P',n,'I'))
P=classe('P',MID,[(9,'w','I'),(9,'b','I'),(9,'r','I'),(9,'n','I')],[
 (1,'<init>','()V',1,1,lambda p:[op(0x2a),('u16',0xb7,p.met(MID,'<init>','()V')),op(0xb1)]),
 (1,'startApp','()V',6,3,lambda p:[
   ldc(p.str('/rgba4.png')),('u16',0xb8,p.met(LCI,'createImage','(Ljava/lang/String;)Ljavax/microedition/lcdui/Image;')),op(0x4c),
   op(0x2b),('u16',0xb6,p.met(LCI,'getWidth','()I')),st(p,'w'),
   op(0x2a),('u16',0xb6,p.met('java/lang/Object','getClass','()Ljava/lang/Class;')),ldc(p.str('/rgba4.png')),
   ('u16',0xb6,p.met('java/lang/Class','getResourceAsStream','(Ljava/lang/String;)Ljava/io/InputStream;')),('u16',0xb6,p.met(IS,'read','()I')),st(p,'b'),
   ldc(p.str('s')),op(4),('u16',0xb8,p.met(RSN,'openRecordStore','(Ljava/lang/String;Z)Ljavax/microedition/rms/RecordStore;')),op(0x4d),
   op(0x2c),op(6),op(0xbc,8),op(0x59),op(4),op(0x10,9),op(0x54),op(3),op(6),('u16',0xb6,p.met(RSN,'addRecord','([BII)I')),op(0x57),
   op(0x2c),op(4),('u16',0xb6,p.met(RSN,'getRecord','(I)[B')),op(4),op(0x33),st(p,'r'),
   op(0x2c),('u16',0xb6,p.met(RSN,'getNumRecords','()I')),st(p,'n'),
   op(0x2c),('u16',0xb6,p.met(RSN,'closeRecordStore','()V')),op(0xb1)]),
 (1,'pauseApp','()V',0,1,lambda p:[op(0xb1)]),
 (1,'destroyApp','(Z)V',0,2,lambda p:[op(0xb1)]),
]+[(9,n,'()I',1,0,(lambda n:lambda p:[('u16',0xb2,p.campo('P',n,'I')),op(0xac)])(n)) for n in 'wbrn'])
open('P.class','wb').write(P)

# ---- patch 7: MIDlet D (ByteArray*/Data*Stream com `new` pelo bytecode) ----
IO='java/io/'
def mt(c,n,d): return lambda p:('u16',0xb6,p.met(IO+c,n,d))
def D_start(p):
    new=lambda c:[('u16',0xbb,p.cls(IO+c)),op(0x59)]
    ini=lambda c,d:('u16',0xb7,p.met(IO+c,'<init>',d))
    inv=lambda c,n,d:('u16',0xb6,p.met(IO+c,n,d))
    sp=lambda n:('u16',0xb3,p.campo('D',n,'I'))
    return (new('ByteArrayOutputStream')+[ini('ByteArrayOutputStream','()V'),op(0x4c)]
     +new('DataOutputStream')+[op(0x2b),ini('DataOutputStream','(Ljava/io/OutputStream;)V'),op(0x4d)]
     +[op(0x2c),ldc(p.inteiro(0x01020304)),inv('DataOutputStream','writeInt','(I)V'),
       op(0x2c),ldc(p.str('Ola')),inv('DataOutputStream','writeUTF','(Ljava/lang/String;)V'),
       op(0x2c),op(0x10,0xfe),inv('DataOutputStream','writeShort','(I)V'),
       op(0x2c),op(4),inv('DataOutputStream','writeBoolean','(Z)V')]
     +new('DataInputStream')+new('ByteArrayInputStream')+[op(0x2b),inv('ByteArrayOutputStream','toByteArray','()[B'),ini('ByteArrayInputStream','([B)V'),
       ini('DataInputStream','(Ljava/io/InputStream;)V'),op(0x4e),
       op(0x2d),inv('DataInputStream','readInt','()I'),sp('i'),
       op(0x2d),inv('DataInputStream','readUTF','()Ljava/lang/String;'),('u16',0xb6,p.met('java/lang/String','length','()I')),sp('u'),
       op(0x2d),inv('DataInputStream','readShort','()S'),sp('s'),
       op(0x2d),inv('DataInputStream','readBoolean','()Z'),sp('z'),op(0xb1)])
D=classe('D',MID,[(9,n,'I') for n in 'iusz'],[
 (1,'<init>','()V',1,1,lambda p:[op(0x2a),('u16',0xb7,p.met(MID,'<init>','()V')),op(0xb1)]),
 (1,'startApp','()V',7,4,D_start),
 (1,'pauseApp','()V',0,1,lambda p:[op(0xb1)]),
 (1,'destroyApp','(Z)V',0,2,lambda p:[op(0xb1)]),
]+[(9,n,'()I',1,0,(lambda n:lambda p:[('u16',0xb2,p.campo('D',n,'I')),op(0xac)])(n)) for n in 'iusz'])
open('D.class','wb').write(D)
with zipfile.ZipFile('recursos.jar','w',zipfile.ZIP_STORED) as z:
    z.writestr('META-INF/MANIFEST.MF',"Manifest-Version: 1.0\r\nMIDlet-1: Recursos, , P\r\nMIDlet-2: Dados, , D\r\nMIDlet-Name: Recursos\r\nMIDlet-Vendor: Ferrix\r\nMIDlet-Version: 1.0.0\r\n\r\n")
    z.writestr('P.class',P); z.writestr('D.class',D); z.writestr('rgba4.png',rgba,compress_type=zipfile.ZIP_DEFLATED)
