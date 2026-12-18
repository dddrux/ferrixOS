// ---------- papel de parede unico: foto do lago (JPEG 1280x720 embutido) ou /home/live/wallpaper.ppm; sem imagem = gradiente ----------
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
// Le /home/live/wallpaper.ppm (P6, 255) e escala (cobrir a tela) com bilinear; falhou -> usa a foto embutida (lago).
static int hdwp(void){ long fd=S2(5,"/home/live/wallpaper.ppm",0); if(fd<0)return 0; long sz=S3(19,fd,0,2); S3(19,fd,0,0); if(sz<64||sz>(8<<20)){S1(6,fd);return 0;}
  u8*b=(u8*)sc(192,0,sz,3,0x22,-1,0); if((long)b<0&&(long)b>-4096){S1(6,fd);return 0;} long n=0,r; while(n<sz&&(r=S3(3,fd,b+n,sz-n))>0)n+=r; S1(6,fd);
  int ok=0; u32 v[3]; long q=2; if(n>3&&b[0]=='P'&&b[1]=='6'){ int k=0; while(k<3&&q<n){ while(q<n&&(b[q]==' '||b[q]=='\n'||b[q]=='\r'||b[q]=='\t'))q++; if(q<n&&b[q]=='#'){while(q<n&&b[q]!='\n')q++;continue;} u32 x=0; while(q<n&&b[q]>='0'&&b[q]<='9')x=x*10+b[q++]-'0'; v[k++]=x; } q++; ok=k==3&&v[2]==255&&v[0]>1&&v[1]>1&&v[0]<=4096&&v[1]<=4096&&q+(long)v[0]*v[1]*3<=n; }
  if(ok){ u32 iw=v[0],ih=v[1],sx=iw*65536/W,sy=ih*65536/H; if(sy<sx)sx=sy; else sy=sx; u32 ox=(iw*65536-W*sx)/2,oy=(ih*65536-H*sy)/2; const u8*px=b+q;
    #define HP(X,Y) ({const u8*c=px+((Y)*iw+(X))*3; c[0]<<16|c[1]<<8|c[2];})
    for(int y=0;y<H;y++){ u32 fy=oy+y*sy,y0=fy>>16,y1=y0<ih-1?y0+1:y0,ay=(fy>>8)&255,*o=bgb+y*W; for(int x=0;x<W;x++){ u32 fx=ox+x*sx,x0=fx>>16,x1=x0<iw-1?x0+1:x0,ax=(fx>>8)&255;
      o[x]=lerp(lerp(HP(x0,y0),HP(x1,y0),ax),lerp(HP(x0,y1),HP(x1,y1),ax),ay); } } }
  sc(91,(long)b,sz,0,0,0,0); return ok; }
static void setwp(int n){ wp=n; if(n>0&&n<=NWP){ if(!bgb){ bgb=(u32*)sc(192,0,W*H*4,3,0x22,-1,0); if((long)bgb<0&&(long)bgb>-4096){bgb=0;wp=0;} }
    if(bgb&&!hdwp()){ if(jload())gen_photo(bgb,W,H); else wp=0; } } else wp=0; damage(0,0,W,H); }
static void modes_load(void){ u32 b[16]; memset(b,0,sizeof b); nmodes=0; if(S3(54,vfd,0x46F2,b)<0)return; for(int i=0;i<8;i++)if(b[2*i]&&b[2*i+1]){ mdw[nmodes]=b[2*i]; mdh[nmodes]=b[2*i+1]; nmodes++; } }
// troca de resolucao: ponto unico (mode_set). Nada desenhado com as dimensoes antigas sobrevive a troca.
static Modo mconf; static long ms(void);
#define ERRP(p) ((long)(p)<0&&(long)(p)>-4096)
static int mode_set(int nw,int nh){ u8 v[160],f[68]; int ow=W,oh=H,op=PITCH;
  if(nw==W&&nh==H)return 1;
  S2(91,fb,op*oh*(fon?2:1)); S2(91,scn,ow*oh*4); if(bgb){S2(91,bgb,ow*oh*4);bgb=0;}
  int ok=S3(54,vfd,0x46F1,nw|(nh<<16))>=0;
  for(int t=0;;t++){ // falhou em consultar/mapear: volta ao modo anterior
    if(S3(54,vfd,0x4600,v)>=0&&S3(54,vfd,0x4602,f)>=0){ W=*(int*)v; H=*(int*)(v+4); PITCH=*(int*)(f+44); fon=S3(54,vfd,0x4621,0)>=0; fpg=0; px0=py0=0; px1=W; py1=H;
      fb=(u32*)sc(192,0,PITCH*H*(fon?2:1),3,1,vfd,0); scn=(u32*)sc(192,0,W*H*4,3,0x22,-1,0);
      if(!ERRP(fb)&&!ERRP(scn))break;
      if(!ERRP(fb))S2(91,fb,PITCH*H*(fon?2:1)); if(!ERRP(scn))S2(91,scn,W*H*4); }
    if(t)S1(1,7); // nem o modo anterior mapeia: encerra a sessao
    ok=0; S3(54,vfd,0x46F1,ow|(oh<<16)); }
  dx0=dy0=dx1=dy1=0; menu_open=0; // a area suja antiga pode ser maior que a tela nova
  int ah=H-PH; for(int i=0;i<MAXW;i++)if(ws[i].used){ Win*w=&ws[i];
    if(w->max){w->x=0;w->y=0;w->w=W;w->h=ah;}
    modo_encaixa(&w->x,&w->y,&w->w,&w->h,W,ah); modo_encaixa(&w->sx,&w->sy,&w->sw,&w->sh,W,ah); }
  for(int k=0;k<3;k++)snap(k); if(mx>=W)mx=W-1; if(my>=H)my=H-1; ox=mx;oy=my;
  cfg_load(); modes_load(); setwp(wp); damage(0,0,W,H); return ok; }
// geometria antes da troca: "Voltar" devolve janelas e icones ao lugar (so guarda a do ultimo modo confirmado)
static struct{int x,y,w,h,sx,sy,sw,sh;}geo[MAXW]; static int gix[ND],giy[ND];
static void geo_guarda(void){ if(mconf.on)return; for(int i=0;i<MAXW;i++){ Win*w=&ws[i]; geo[i].x=w->x; geo[i].y=w->y; geo[i].w=w->w; geo[i].h=w->h; geo[i].sx=w->sx; geo[i].sy=w->sy; geo[i].sw=w->sw; geo[i].sh=w->sh; }
  for(int k=0;k<ND;k++){ gix[k]=dpx[k]; giy[k]=dpy[k]; } }
static void geo_volta(void){ for(int i=0;i<MAXW;i++)if(ws[i].used){ Win*w=&ws[i]; w->x=geo[i].x; w->y=geo[i].y; w->w=geo[i].w; w->h=geo[i].h; w->sx=geo[i].sx; w->sy=geo[i].sy; w->sw=geo[i].sw; w->sh=geo[i].sh; }
  for(int k=0;k<ND;k++){ dpx[k]=gix[k]; dpy[k]=giy[k]; } }
static void apply_res(int nw,int nh){ int ow=W,oh=H; if(nw==W&&nh==H)return; geo_guarda(); if(mode_set(nw,nh))modo_pede(&mconf,ow,oh,ms()); }
// outro programa (xrandr) trocou o modo: remapeia e pede confirmacao
static void modo_externo(void){ u32 v[40]; if(S3(54,vfd,0x4600,v)<0)return; int ow=W,oh=H; if((int)v[0]==W&&(int)v[1]==H)return;
  geo_guarda(); if(mode_set(v[0],v[1]))modo_pede(&mconf,ow,oh,ms()); }
static void modo_fim(int manter){ mconf.on=0; if(!manter&&mode_set(mconf.w,mconf.h))geo_volta(); damage(0,0,W,H); if(manter)cfg_save(); }
#define MDX (W/2-150)
#define MDY (H/2-50)
static void modo_desenha(void){ char n[4]; int s=modo_resta(&mconf,ms()),k=0; if(s>9)n[k++]='0'+s/10; n[k++]='0'+s%10; n[k]=0;
  fill(MDX,MDY,300,100,0x24262b); fill(MDX,MDY,300,2,acc);
  text(MDX+16,MDY+14,"Manter esta resolucao?",0xffffff,-1,1); text(MDX+16,MDY+34,"Voltando em (s):",0xb0b4bc,-1,1); text(MDX+24+txw("Voltando em (s):"),MDY+34,n,0xffffff,-1,1);
  fill(MDX+16,MDY+62,126,26,acc); text(MDX+28,MDY+67,"Manter (Enter)",0xffffff,-1,1);
  fill(MDX+158,MDY+62,126,26,0x3a3d44); text(MDX+170,MDY+67,"Voltar (Esc)",0xffffff,-1,1); }
static void modo_clique(void){ if(my<MDY+62||my>=MDY+88)return; if(mx>=MDX+16&&mx<MDX+142)modo_fim(1); else if(mx>=MDX+158&&mx<MDX+284)modo_fim(0); }
static int pwr; /* 0 normal, 1 desligando, 2 reiniciando, 3 suspenso (tela preta, sem texto; suspenso acorda com tecla/mouse) */
// caminho curto: a area suja cabe no jogo da janela do topo e nada a cobre -> sem recompor nem esperar vsync
static int render_jogo(void){ if(!nz||menu_open||mconf.on||pwr)return 0; Win*w=&ws[zo[nz-1]]; if(w->type!=T_GBA||w->min||gpid<=0)return 0;
  int x=w->x+2,y=w->y+TH,cw=w->w-4,ch=w->h-TH-2; if(dx0<x||dy0<y||dx1>x+cw||dy1>y+ch||dy1>H-PH)return 0;
  gba_draw(x,y,cw,ch); sl_draw(); blit(dx0,dy0,dx1,dy1); dx1=dx0=0; return 1; }
static void senha_desenha(void){ int x=W/2-200,y=H/2-55; char m[64]; for(int i=0;i<sn.n;i++)m[i]='*'; m[sn.n]=0;
  fill(x,y,400,110,0x2b303b); text(x+12,y+10,"Senha da rede",0xffffff,-1,1); text(x+150,y+10,sn.ssid,0x7fd0ff,-1,1);
  fill(x+12,y+36,376,26,0x11151c); text(x+18,y+41,m,0xffffff,-1,1); text(x+12,y+80,"Enter conecta (min. 8) - Esc cancela",0x9aa4b2,-1,1); }
static void dpaste(void){ if(dck<0||!ws[dck].used||!dcache)return; Win*w=&ws[dck]; int y0=w->y>cy0?w->y:cy0,y1=w->y+dch<cy1?w->y+dch:cy1,x0=w->x>cx0?w->x:cx0,x1=w->x+dcw<cx1?w->x+dcw:cx1; if(x1<=x0)return;
  for(int y=y0;y<y1;y++){ u32*d=scn+y*W+x0,*s=dcache+(y-w->y)*dcw+(x0-w->x); unsigned n=x1-x0; __asm__ volatile("rep movsl":"+D"(d),"+S"(s),"+c"(n)::"memory"); } }
static void render(void){ if(dx1<=dx0)return; cx0=dx0;cy0=dy0;cx1=dx1;cy1=dy1;
  if(render_jogo())return;
  for(int y=dy0;y<dy1;y++){ if(wp&&bgb){ u32*d=scn+y*W+cx0,*sr=bgb+y*W+cx0; unsigned n=cx1-cx0; __asm__ volatile("rep movsl":"+D"(d),"+S"(sr),"+c"(n)::"memory"); } else { u32 c=0x1a2a44+((y*0x20/H)<<8)+((y*0x30/H)); fill(0,y,W,1,c); } }
  for(int k=0;k<ND;k++){ if(!DOK(k))continue; int x=dpx[k],y=dpy[k],lx=x+16-txw(dlb[k])/2; icon32(x,y,dic[k]); lf=acc; if(k==dsel)fill(lx-2,y+34,txw(dlb[k])+4,16,acc); else text(lx+1,y+37,dlb[k],0x000000,-1,1); text(lx,y+36,dlb[k],0xffffff,-1,1); }
  for(int k=0;k<nz;k++){int i=zo[k]; if(!ws[i].min&&i!=dck)draw_win(i);} dpaste(); draw_panel(); sl_draw(); if(menu_open)draw_menu();
  if(mconf.on)modo_desenha();
  if(sn.on)senha_desenha();
  if(pwr)fill(0,0,W,H,0);
  if(!fon&&dck<0&&(dx1-dx0)*(dy1-dy0)>W*H/8)S3(54,vfd,0x40044620,0);   /* so areas grandes esperam o vsync: cursor/hover/texto nao precisam (a espera gira em inb(0x3DA), lento no VIA) */ // FBIO_WAITFORVSYNC (com 2 paginas a troca e atomica e nao precisa esperar)
  blit(dx0,dy0,dx1,dy1); dx1=dx0=0; }
static void dend(void){ if(dck<0)return; int k=dck; dck=-1; if(dcache){ S2(91,dcache,dcw*dch*4); dcache=0; } if(ws[k].used)wdamage(k); }
static void dcap(int i){ Win*w=&ws[i]; dck=-1; if(!nz||zo[nz-1]!=i||w->min||w->max||w->type==T_GBA||menu_open||mconf.on||pwr||sn.on||w->x<0||w->y<0||w->x+w->w>W||w->y+w->h>H-PH||w->w*w->h<20000)return;
  render(); u32*c=(u32*)sc(192,0,w->w*w->h*4,3,0x22,-1,0); if((long)c<0&&(long)c>-4096)return;
  for(int y=0;y<w->h;y++){ u32*d=c+y*w->w,*s=scn+(w->y+y)*W+w->x; unsigned n=w->w; __asm__ volatile("rep movsl":"+D"(d),"+S"(s),"+c"(n)::"memory"); }
  dcache=c; dcw=w->w; dch=w->h; dck=i; }
