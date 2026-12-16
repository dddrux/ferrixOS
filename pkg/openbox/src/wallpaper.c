// ---------- papeis de parede HD: foto JPEG 1280x720 embutida + 3 cenas desenhadas na resolucao da tela ----------
extern const u8 wall_jpg[],wall_jpg_end[];
__asm__(".pushsection .rodata\n.balign 4\n.globl wall_jpg\nwall_jpg:\n.incbin \"userland/wall.jpg\"\n.globl wall_jpg_end\nwall_jpg_end:\n.popsection");
static u32*bgb;
static u32 lerp(u32 a,u32 b,u32 t){ return (((((a&0xff00ff)*(256-t)+(b&0xff00ff)*t)>>8)&0xff00ff))|(((((a&0xff00)*(256-t)+(b&0xff00)*t)>>8)&0xff00)); }
// Decodificador JPEG minimo (baseline 4:2:0, o que o tools/mkwall.py gera). So inteiros.
typedef struct{u8 n[17],s[256];}Huf;
static struct{const u8*p,*end;u32 bit;int left,w,ht,st;u8*pl[3];u8 q[4][64];Huf h[2][2];}J;
static int jbit(void){ if(!J.left){ u32 c=0; if(J.p<J.end){ c=*J.p; if(c!=0xff)J.p++; else if(J.p[1]==0)J.p+=2; else c=0; } J.bit=c; J.left=8; } return (J.bit>>--J.left)&1; }
static int jsym(const Huf*h){ int code=0,first=0,idx=0; for(int l=1;l<=16;l++){ code|=jbit(); int n=h->n[l]; if(code-first<n)return h->s[idx+code-first]; idx+=n; first=(first+n)<<1; code<<=1; } return 0; }
static int jval(int n){ int v=0; for(int i=0;i<n;i++)v=v*2+jbit(); return n&&v<(1<<(n-1))?v-(1<<n)+1:v; }
static const short jc[8][8]={{1448,1448,1448,1448,1448,1448,1448,1448},{2009,1703,1138,400,-400,-1138,-1703,-2009},{1892,784,-784,-1892,-1892,-784,784,1892},{1703,-400,-2009,-1138,1138,2009,400,-1703},{1448,-1448,-1448,1448,1448,-1448,-1448,1448},{1138,-2009,400,1703,-1703,-400,2009,-1138},{784,-1892,1892,-784,-784,1892,-1892,784},{400,-1138,1703,-2009,2009,-1703,1138,-400}};
static const u8 jzz[64]={0,1,8,16,9,2,3,10,17,24,32,25,18,11,4,5,12,19,26,33,40,48,41,34,27,20,13,6,7,14,21,28,35,42,49,56,57,50,43,36,29,22,15,23,30,37,44,51,58,59,52,45,38,31,39,46,53,60,61,54,47,55,62,63};
static void jblock(int c,int*dc,u8*out,int stride){ int f[64],t[64]; memset(f,0,sizeof f); const u8*q=J.q[c?1:0]; int tb=c?1:0;
  *dc+=jval(jsym(&J.h[0][tb])); f[0]=*dc*q[0];
  for(int k=1;k<64;k++){ int rs=jsym(&J.h[1][tb]),r=rs>>4,n=rs&15; if(!n){ if(r!=15)break; k+=15; continue; } k+=r; if(k>63)break; f[jzz[k]]=jval(n)*q[k]; }
  for(int v=0;v<8;v++)for(int x=0;x<8;x++){ int a=0; for(int u=0;u<8;u++)a+=jc[u][x]*f[v*8+u]; t[v*8+x]=a>>9; }
  for(int x=0;x<8;x++)for(int y=0;y<8;y++){ int a=0; for(int v=0;v<8;v++)a+=jc[v][y]*t[v*8+x]; a=((a+(1<<14))>>15)+128; out[y*stride+x]=a<0?0:a>255?255:a; } }
static int jload(void){ if(J.st)return J.st>0; J.st=-1; const u8*p=wall_jpg+2; J.end=wall_jpg_end; int ok=0;
  while(p+4<J.end&&p[0]==0xff){ int m=p[1],len=p[2]<<8|p[3]; const u8*d=p+4,*e=p+2+len;
    if(m==0xdb)while(d<e){ int id=*d++&3; for(int i=0;i<64;i++)J.q[id][i]=*d++; }
    else if(m==0xc4)while(d<e){ int cl_=*d>>4&1,id=*d++&1,tot=0; Huf*h=&J.h[cl_][id]; for(int i=1;i<=16;i++){h->n[i]=*d++;tot+=h->n[i];} for(int i=0;i<tot&&i<256;i++)h->s[i]=*d++; }
    else if(m==0xc0){ J.ht=d[1]<<8|d[2]; J.w=d[3]<<8|d[4]; ok=d[5]==3&&d[7]==0x22; }
    else if(m==0xda){ p=e; break; }
    p=e; }
  if(!ok||J.w>2048||J.ht>2048)return 0;
  int mx_=(J.w+15)/16,my_=(J.ht+15)/16,ys=mx_*16,cs=mx_*8; long sz=ys*my_*16+2*cs*my_*8;
  u8*m=(u8*)sc(192,0,sz,3,0x22,-1,0); if((long)m<0&&(long)m>-4096)return 0;
  J.pl[0]=m; J.pl[1]=m+ys*my_*16; J.pl[2]=J.pl[1]+cs*my_*8; J.p=p; J.left=0; int dc[3]={0,0,0};
  for(int y=0;y<my_;y++)for(int x=0;x<mx_;x++){ for(int k=0;k<4;k++)jblock(0,&dc[0],J.pl[0]+(y*16+(k>>1)*8)*ys+x*16+(k&1)*8,ys);
      for(int c=1;c<3;c++)jblock(c,&dc[c],J.pl[c]+y*8*cs+x*8,cs); }
  J.st=1; return 1; }
static int jsmp(const u8*p,int stride,int w,int h,int fx,int fy){ if(fx<0)fx=0; if(fy<0)fy=0; int x=fx>>16,y=fy>>16,ax=(fx>>8)&255,ay=(fy>>8)&255;
  if(x>=w-1){x=w-1;ax=0;} if(y>=h-1){y=h-1;ay=0;} p+=y*stride+x; int dx_=ax?1:0,dy_=ay?stride:0;
  int a=p[0]*(256-ax)+p[dx_]*ax,b=p[dy_]*(256-ax)+p[dy_+dx_]*ax; return (a*(256-ay)+b*ay)>>16; }
static int u8c(int v){ return v<0?0:v>255?255:v; }
static void gen_photo(u32*d,int w,int h){ int iw=J.w,ih=J.ht,ys=(iw+15)/16*16,cs=ys/2; int sx=iw*65536/w,sy=ih*65536/h; if(sy<sx)sx=sy;
  int ox_=(iw*65536-w*sx)/2,oy_=(ih*65536-h*sx)/2;
  for(int y=0;y<h;y++){ int fy=oy_+y*sx; for(int x=0;x<w;x++){ int fx=ox_+x*sx;
      int Y=jsmp(J.pl[0],ys,iw,ih,fx,fy),cb=jsmp(J.pl[1],cs,(iw+1)/2,(ih+1)/2,fx/2-16384,fy/2-16384)-128,cr=jsmp(J.pl[2],cs,(iw+1)/2,(ih+1)/2,fx/2-16384,fy/2-16384)-128;
      d[y*w+x]=u8c(Y+((91881*cr)>>16))<<16|u8c(Y-((22554*cb+46802*cr)>>16))<<8|u8c(Y+((116130*cb)>>16)); } } }
// ---- cenas: bordas com antialias (cobertura 0..256), sem blocos em nenhuma resolucao ----
static int isin(u32 a){ a&=0xfffff; int b=a&0x7ffff,v=((b>>5)*((0x80000-b)>>5))>>12; return a&0x80000?-v:v; }   // +-16384, periodo 1<<20
static int clp(int v){ return v<0?0:v>256?256:v; }
// borda ondulada de cada coluna, em pixels*256
static void edge(int*e,int w,int h,int base,int amp,int f1,int ph){ for(int x=0;x<w;x++){ u32 a=(u32)(x*(0x100000/16)/w)*f1; 
      int v=isin(a+ph)*3+isin(a*2+a/3+ph*7); e[x]=h*base/1000*256+((h*amp/1000*(v>>6))>>2); } }
static u32 grad(const u32*c,int n,int y,int h){ int t=y*(n-1)*256/h,i=t>>8; if(i>n-2){i=n-2;t=(n-1)<<8;} return lerp(c[i],c[i+1],t-(i<<8)); }
static int eb[5][2048];
static void gen_scene(int n,u32*d,int w,int h){ if(w>2048)return;
  static const u32 sk1[3]={0x040818,0x0c1c40,0x1a4060},sk2[5]={0x1b1650,0x6a2c91,0xd6457a,0xff8c42,0xffd166},sk3[3]={0x0b2f7a,0x1a8fe3,0x8ff0e0};
  static const u32 au[3]={0x35f29a,0x2ad4e8,0x9a5cf0},mt[3]={0x8a3574,0x511f60,0x22103a},wv[5]={0x2ec4b6,0x1f7fe0,0x5e60ce,0x7b1fb0,0x2a0a52};
  if(n==2){ for(int k=0;k<3;k++)edge(eb[k],w,h,270+k*140,45,9+k*5,k*330000); edge(eb[3],w,h,880,28,21,90000); }
  else if(n==3){ for(int k=0;k<3;k++)edge(eb[k],w,h,740+k*80,34-k*4,17+k*9,k*410000+50000); }
  else for(int k=0;k<5;k++)edge(eb[k],w,h,480+k*105,32,12+k*3,k*230000);
  int sx=w*62/100,sy=h*63/100,r=h*11/100; if(r<2)r=2;
  for(int y=0;y<h;y++){ int Y=y*256; u32*o=d+y*w; u32 bg=n==2?grad(sk1,3,y,h):n==3?grad(sk2,5,y,h):grad(sk3,3,y,h);
    for(int x=0;x<w;x++){ u32 c=bg;
      if(n==2){ u32 hs=((u32)x*73856093u)^((u32)y*19349663u); hs^=hs>>13; hs*=0x5bd1e995; if(w>400&&(hs>>8)%1100==0)c=lerp(c,0xffffff,hs&255);
        for(int k=0;k<3;k++){ int dy=(Y-eb[k][x])>>8,tail=dy<0?h*26/100:h*6/100; if(tail<1)tail=1; int t=256-(dy<0?-dy:dy)*256/tail; if(t<=0)continue;
          int m=170+(isin((u32)(x*(0x100000/16)/w)*(70+k*23)+k*200000)>>8); c=lerp(c,au[k],((t*t>>8)*m)>>8); }
        c=lerp(c,0x03060e,clp(Y-eb[3][x]+128)); }
      else if(n==3){ int dx=x-sx,dy=y-sy,d2=dx*dx+dy*dy,g=9*r*r; if(d2<g){ int t=(g-d2)/(g/256+1); c=lerp(c,0xffc27a,(t*t)>>9); }
        if(d2<(r+2)*(r+2))c=lerp(c,0xfff1c0,clp((r*r-d2)*128/r+128));
        for(int k=0;k<3;k++)c=lerp(c,mt[k],clp(Y-eb[k][x]+128)); }
      else for(int k=0;k<5;k++){ int e=Y-eb[k][x]; if(e>-128){ int sh=clp(256-(e>>8)*1024/h); u32 wc=lerp(wv[k],0xffffff,sh>200?(sh-200):0); c=lerp(c,wc,clp(e+128)); } }
      o[x]=c; } } }
static void gen_wp(int n,u32*d,int w,int h){ if(n==1){ if(jload())gen_photo(d,w,h); else gen_scene(4,d,w,h); } else gen_scene(n,d,w,h); }
static u32*wp_thumb(int n){ static u32*t; static int done[NWP+1]; if(!t){ t=(u32*)sc(192,0,NWP*112*62*4,3,0x22,-1,0); if((long)t<0&&(long)t>-4096){t=0;return 0;} }
  u32*d=t+(n-1)*112*62; if(!done[n]){ gen_wp(n,d,112,62); done[n]=1; } return d; }
// Wallpaper 1 em HD: le /home/live/wallpaper.ppm (P6, 255) e escala (cobrir a tela) com bilinear; falhou -> usa a foto embutida.
static int hdwp(void){ long fd=S2(5,"/home/live/wallpaper.ppm",0); if(fd<0)return 0; long sz=S3(19,fd,0,2); S3(19,fd,0,0); if(sz<64||sz>(8<<20)){S1(6,fd);return 0;}
  u8*b=(u8*)sc(192,0,sz,3,0x22,-1,0); if((long)b<0&&(long)b>-4096){S1(6,fd);return 0;} long n=0,r; while(n<sz&&(r=S3(3,fd,b+n,sz-n))>0)n+=r; S1(6,fd);
  int ok=0; u32 v[3]; long q=2; if(n>3&&b[0]=='P'&&b[1]=='6'){ int k=0; while(k<3&&q<n){ while(q<n&&(b[q]==' '||b[q]=='\n'||b[q]=='\r'||b[q]=='\t'))q++; if(q<n&&b[q]=='#'){while(q<n&&b[q]!='\n')q++;continue;} u32 x=0; while(q<n&&b[q]>='0'&&b[q]<='9')x=x*10+b[q++]-'0'; v[k++]=x; } q++; ok=k==3&&v[2]==255&&v[0]>1&&v[1]>1&&v[0]<=4096&&v[1]<=4096&&q+(long)v[0]*v[1]*3<=n; }
  if(ok){ u32 iw=v[0],ih=v[1],sx=iw*65536/W,sy=ih*65536/H; if(sy<sx)sx=sy; else sy=sx; u32 ox=(iw*65536-W*sx)/2,oy=(ih*65536-H*sy)/2; const u8*px=b+q;
    #define HP(X,Y) ({const u8*c=px+((Y)*iw+(X))*3; c[0]<<16|c[1]<<8|c[2];})
    for(int y=0;y<H;y++){ u32 fy=oy+y*sy,y0=fy>>16,y1=y0<ih-1?y0+1:y0,ay=(fy>>8)&255,*o=bgb+y*W; for(int x=0;x<W;x++){ u32 fx=ox+x*sx,x0=fx>>16,x1=x0<iw-1?x0+1:x0,ax=(fx>>8)&255;
      o[x]=lerp(lerp(HP(x0,y0),HP(x1,y0),ax),lerp(HP(x0,y1),HP(x1,y1),ax),ay); } } }
  sc(91,(long)b,sz,0,0,0,0); return ok; }
static void setwp(int n){ wp=n; if(n>0&&n<=NWP){ if(!bgb){ bgb=(u32*)sc(192,0,W*H*4,3,0x22,-1,0); if((long)bgb<0&&(long)bgb>-4096){bgb=0;wp=0;} }
    if(bgb&&!(n==1&&hdwp()))gen_wp(n,bgb,W,H); } else wp=0; damage(0,0,W,H); }
static void modes_load(void){ u32 b[16]; memset(b,0,sizeof b); nmodes=0; if(S3(54,vfd,0x46F2,b)<0)return; for(int i=0;i<8;i++)if(b[2*i]&&b[2*i+1]){ mdw[nmodes]=b[2*i]; mdh[nmodes]=b[2*i+1]; nmodes++; } }
// troca a resolucao em execucao: kernel muda o modo, aqui remapeia fb/buffers e reencaixa janelas e icones
static void apply_res(int nw,int nh){ if(nw==W&&nh==H)return; u8 v[160],f[68]; int ow=W,oh=H,op=PITCH;
  if(S3(54,vfd,0x46F1,nw|(nh<<16))<0)return; if(S3(54,vfd,0x4600,v)<0||S3(54,vfd,0x4602,f)<0)return;
  W=*(int*)v; H=*(int*)(v+4); PITCH=*(int*)(f+44); menu_open=0;
  S2(91,fb,op*oh); S2(91,scn,ow*oh*4); if(bgb){S2(91,bgb,ow*oh*4);bgb=0;}
  fb=(u32*)sc(192,0,PITCH*H,3,1,vfd,0); scn=(u32*)sc(192,0,W*H*4,3,0x22,-1,0);
  int ah=H-PH; for(int i=0;i<MAXW;i++)if(ws[i].used){ Win*w=&ws[i];
    if(w->max){w->x=0;w->y=0;w->w=W;w->h=ah;}
    if(w->w>W)w->w=W; if(w->h>ah)w->h=ah; if(w->x+w->w>W)w->x=W-w->w; if(w->y+w->h>ah)w->y=ah-w->h; if(w->x<0)w->x=0; if(w->y<0)w->y=0;
    if(w->sw>W)w->sw=W; if(w->sh>ah)w->sh=ah; if(w->sx+w->sw>W)w->sx=W-w->sw; if(w->sy+w->sh>ah)w->sy=ah-w->sh; if(w->sx<0)w->sx=0; if(w->sy<0)w->sy=0; }
  for(int k=0;k<3;k++)snap(k); if(mx>=W)mx=W-1; if(my>=H)my=H-1; ox=mx;oy=my;
  cfg_load(); modes_load(); setwp(wp); damage(0,0,W,H); }
static void render(void){ if(dx1<=dx0)return; cx0=dx0;cy0=dy0;cx1=dx1;cy1=dy1;
  for(int y=dy0;y<dy1;y++){ if(wp&&bgb){ u32*d=scn+y*W+cx0,*sr=bgb+y*W+cx0; unsigned n=cx1-cx0; __asm__ volatile("rep movsl":"+D"(d),"+S"(sr),"+c"(n)::"memory"); } else { u32 c=0x1a2a44+((y*0x20/H)<<8)+((y*0x30/H)); fill(0,y,W,1,c); } }
  for(int k=0;k<3;k++){ int x=dpx[k],y=dpy[k],lx=x+16-slen(dlb[k])*4; icon32(x,y,dic[k]); lf=acc; if(k==dsel)fill(lx-2,y+34,slen(dlb[k])*8+4,16,acc); else text(lx+1,y+37,dlb[k],0x000000,-1,1); text(lx,y+36,dlb[k],0xffffff,-1,1); }
  if(ilive){ icon32(W-70,20,IC32_INST); text(W-94,56,"Instalador",0xffffff,-1,1); }
  for(int k=0;k<nz;k++){int i=zo[k]; if(!ws[i].min)draw_win(i);} draw_panel(); if(menu_open)draw_menu();
  S3(54,vfd,0x40044620,0); // FBIO_WAITFORVSYNC
  blit(dx0,dy0,dx1,dy1); dx1=dx0=0; }
