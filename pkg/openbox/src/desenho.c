// ---------- desenho ----------
// GBA 240x160 -> janela (vizinho mais proximo). Mapa de colunas montado 1x por chamada (antes: 2 divisoes por pixel); linha de origem repetida = copia da linha ja pronta (rep movsl)
static short gxm[4096];
static void gba_draw(int cx,int cy,int cw,int ch){ if(cw<=0||ch<=0)return; int x0=cx>cx0?cx:cx0,x1=cx+cw<cx1?cx+cw:cx1,y0=cy>cy0?cy:cy0,y1=cy+ch<cy1?cy+ch:cy1,n=x1-x0; if(n<=0||y1<=y0||n>4096)return;
  int x2=cw==480&&ch==320,xo=x0-cx; if(!x2)for(int i=0;i<n;i++)gxm[i]=(x0+i-cx)*240/cw; int ls=-1; u32*pd=0;
  for(int py=y0;py<y1;py++){ int sy=(py-cy)*160/ch; u32*d=scn+py*W+x0;
    if(sy==ls){ u32*s=pd; unsigned c=n; __asm__ volatile("rep movsl":"+D"(d),"+S"(s),"+c"(c)::"memory"); }
    else { const u32*src=gbuf+sy*240; if(x2)for(int i=0;i<n;i++)d[i]=src[(xo+i)>>1]; else for(int i=0;i<n;i++)d[i]=src[gxm[i]]; ls=sy; }
    pd=scn+py*W+x0; } }
static void gba_vazio(int cx,int cy,int cw,int ch){ fill(cx,cy,cw,ch,0x000000); const char*a="Nenhuma ROM carregada",*b="Escolha um arquivo .gba no gerenciador de arquivos";
  text(cx+(cw-txw(a))/2,cy+ch/2-40,a,0x9aa3ad,-1,1); abtn(cx+(cw-140)/2,cy+ch/2-8,140,28,"Abrir ROM...",0); text(cx+(cw-txw(b))/2,cy+ch/2+36,b,0x6b737d,-1,1); }
static void wbord(int x,int y,int w,int h,u32 c,int raw,int sq){ void(*F)(int,int,int,int,u32)=raw?rfill:fill; if(sq){ F(x,y,w,h,c); return; }   // moldura com cantos de 2 px arredondados (janela maximizada: reta)
  F(x+2,y,w-4,1,c); F(x+1,y+1,w-2,1,c); F(x,y+2,w,h-4,c); F(x+1,y+h-2,w-2,1,c); F(x+2,y+h-1,w-4,1,c); }
static void draw_win(int i){ Win*w=&ws[i]; int f=(i==focus); int x=w->x,y=w->y;
  if(f){ wbord(x,y,w->w,w->h,mix(acc,0,110),1,w->max); for(int r=0;r<TH-1;r++)rfill(x+1,y+1+r,w->w-2,1,mix(mix(acc,0xffffff,40),acc,r*256/(TH-2))); lf=acc; }
  else { wbord(x,y,w->w,w->h,0x14181e,0,w->max); fill(x+1,y+1,w->w-2,TH-1,0x3a404a); }
  char t[40]; tfit(t,w->title,w->w-24-66,40); icon(x+4,y+2,wicon(w->type)); text(x+24,y+2,t,0xffffff,-1,1);
  for(int k=0;k<3;k++){ int bx=x+w->w-20*(3-k)-1; u32 g; if(k==2&&f){ rbox(bx,y+3,17,15,0xa84a4a); g=0xffffff; } else { lf=f?acc:0x3a404a; g=fcol(0xffffff); }
    if(k==0)rfill(bx+4,y+13,9,2,g); else if(k==1){ rfill(bx+4,y+6,9,2,g); rfill(bx+4,y+13,9,1,g); rfill(bx+4,y+6,1,8,g); rfill(bx+12,y+6,1,8,g); } else for(int d=0;d<8;d++){ rfill(bx+4+d,y+6+d,2,1,g); rfill(bx+11-d,y+6+d,2,1,g); } }
  int cx=x+2,cy=y+TH,cw=w->w-4,ch=w->h-TH-2;
  if(w->type==T_GBA){ if(gpid>0)gba_draw(cx,cy,cw,ch); else gba_vazio(cx,cy,cw,ch); }
  else if(w->type==T_TERM){ Term*tt=&tm[w->ti]; fill(cx,cy,cw,ch,light?0xf4f4f0:0x101418); u32 pc=light?acc:((acc>>1)&0x7f7f7f)+0x7f7f7f; int rows=(ch-4)/16,cols=(cw-8)/8; if(cols>TC-1)cols=TC-1; if(rows<1)rows=1;
    int s=tt->n-rows;if(s<0)s=0; for(int r=0;s+r<tt->n&&r<rows;r++){ char ln[TC+1];memcpy(ln,tt->l[s+r],TC);ln[cols]=0; unsigned pl=tt->pl[s+r]; if(pl&&pl<=(unsigned)cols){ unsigned c=0; while(c<pl&&ln[c]!=':')c++;
      for(int k=0;ln[k];k++){u32 col=(unsigned)k<c?0x55ff55:(unsigned)k==c?0xffffff:(unsigned)k<pl-2?pc:0xffffff; gch(cx+4+k*8,cy+2+r*16,(u8)ln[k],col,-1,1);} }
    else for(int k=0;ln[k];k++){ int q=tt->co[s+r][k]; u32 col=q?pal256(q-1):0xd0d0d0; if(light&&q)col=(col>>1)&0x7f7f7f; gch(cx+4+k*8,cy+2+r*16,(u8)ln[k],col,-1,1); } }
    if(f&&bl){int r=tt->n-1-s; if(r<rows)fill(cx+4+tt->cx*8,cy+2+r*16+13,8,2,pc);} }
  else if(w->type==T_CLOCK){ fill(cx,cy,cw,ch,0x14202e); char b[12];clockstr(b,1); int tw=8*8*3; text(cx+(cw-tw)/2,cy+(ch-48)/2,b,0x7fd0ff,-1,3); }
  else if(w->type==T_ERR){ fill(cx,cy,cw,ch,0x1c2530); fill(cx+10,cy+12,28,28,0xc04040); text(cx+19,cy+18,"!",0xffffff,-1,2); text(cx+48,cy+10,"O programa travou",0xffffff,-1,1); text(cx+48,cy+30,err_nm,0xffd070,-1,1); char eb[40]; errsig(eb,err_sg); text(cx+48,cy+50,eb,0xb0c0d0,-1,1); text(cx+12,cy+74,"Detalhes gravados no FERRIX.LOG",0xb0c0d0,-1,1); abtn(cx+(cw-80)/2,cy+ch-34,80,24,"OK",0); }
  else if(w->type==T_INST)dinst(cx,cy,cw,ch);
  else if(w->type==T_NOTES)dnotes(w,cx,cy,cw,ch); else if(w->type==T_CALC)dcalc(w,cx,cy,cw,ch); else if(w->type==T_FILES)dfiles(w,cx,cy,cw,ch); else if(w->type==T_APPEAR)dappear(w,cx,cy,cw,ch); else if(w->type==T_TASKS)dtasks(w,cx,cy,cw,ch);
  else { fill(cx,cy,cw,ch,0x1c2530); text(cx+12,cy+12,"rx 0.6 - X para o Ferrix",0xffffff,-1,1); text(cx+12,cy+36,"Gerenciador estilo Openbox",0xb0c0d0,-1,1);
    text(cx+12,cy+60,"Alt+Tab troca  Alt+F4 fecha",0xb0c0d0,-1,1); text(cx+12,cy+80,"Ctrl+Alt+T term  Alt+F1 menu",0xb0c0d0,-1,1); text(cx+12,cy+100,"Ctrl+Alt+Backspace sai",0xb0c0d0,-1,1); } }
// ---- Wi-Fi na barra: le /proc/wifi (state/ssid/ip/ap), icone de barras e menu de redes ----
static char wf_st[8]="nodev",wf_ssid[34]; static int wf_n,wf_h; static struct{char s[34];int b,sec;}wf_ap[8];
static int wpre(const char*s,const char*p){ while(*p)if(*s++!=*p++)return 0; return 1; }
static int wf_bars(void){ for(int i=0;i<wf_n;i++)if(seq(wf_ssid,wf_ap[i].s))return wf_ap[i].b; return 2; }
static int wf_read(void){ static char b[900]; long n=-1,fd=S2(5,"/proc/wifi",0); if(fd>=0){n=S3(3,fd,b,899);S1(6,fd);} if(n<0)n=0; b[n]=0;
  char st[8]="nodev",ss[34]=""; int c=0,h=0; wf_n=0;
  for(char*p=b;*p;){ char*e=p; while(*e&&*e!='\n')e++; int last=!*e; *e=0;
    if(wpre(p,"state "))scpy(st,p+6,8); else if(wpre(p,"ssid "))scpy(ss,p+5,34);
    else if(wpre(p,"ap ")&&wf_n<8&&p[3]&&p[4]&&p[5]&&p[6]){ wf_ap[wf_n].b=p[3]-'0'; wf_ap[wf_n].sec=p[5]-'0'; scpy(wf_ap[wf_n].s,p+7,34); wf_n++; }
    if(last)break; p=e+1; }
  for(const char*q=b;*q;q++)h=h*31+*q; c=h!=wf_h; wf_h=h; scpy(wf_st,st,8); scpy(wf_ssid,ss,34); return c; }
static void wf_icon(int x,int y){ int up=seq(wf_st,"up"),busy=seq(wf_st,"scan")||seq(wf_st,"conn");
  icon(x+6,y+6,up?IC_NET:busy?IC_NETBUSY:IC_NETOFF);
  if(up){ int nb=wf_bars(); for(int i=0;i<4;i++)fill(x+7+i*4,y+PH-4,3,2,i<nb?0x7fd0ff:0x59616e); } } // sinal
// ---- Volume na barra: le/escreve /proc/volume (vol N / mute M); icone muda com o nivel; menu em entrada.c, roda do mouse sobre o icone ----
static int vol_v=100,vol_m,vol_i;
static void vol_read(void){ char b[40]; long n=-1,fd=S2(5,"/proc/volume",0); if(fd>=0){n=S3(3,fd,b,39);S1(6,fd);} if(n<6)return; b[n]=0; int v=0; const char*p=b+4; while(*p>='0'&&*p<='9')v=v*10+*p++-'0'; vol_v=v; while(*p&&*p!='\n')p++; if(*p)p++; vol_m=p[0]=='m'&&p[5]=='1'; }
static int vol_ic(void){ return vol_m||!vol_v?IC_VOLX:vol_v<34?IC_VOLL:vol_v<67?IC_VOLM:IC_VOLH; }
static char*vol_num(char*d,int n){ if(n>=100){*d++='1';*d++='0';*d++='0';} else { if(n>=10)*d++='0'+n/10; *d++='0'+n%10; } *d=0; return d; }
static void vol_cmd(const char*s){ long fd=S3(5,"/proc/volume",1,0); if(fd>=0){ int n=0; while(s[n])n++; S3(4,fd,s,n); S1(6,fd); } vol_read(); damage(W-137,H-PH-140,34,140+PH); }
static void vol_set(int n){ if(n<0)n=0; if(n>100)n=100; char c[12]="set "; char*e=vol_num(c+4,n); *e++='\n'; *e=0; vol_cmd(c); }
// slider: clique no icone abre; arraste (swipe) ajusta
static int sl_open;
#define SLX (W-137)
#define SLY (H-PH-140)
static int sl_hit(void){ return sl_open&&mx>=SLX&&mx<SLX+34&&my>=SLY&&my<H-PH; }
static void sl_draw(void){ if(!sl_open)return; int v=vol_m?0:vol_v; char t[8]; vol_num(t,v); fill(SLX,SLY,34,138,0x252a33); box(SLX,SLY,34,138,0x434c5a); text(SLX+17-txw(t)/2,SLY+5,t,0xffffff,-1,1);
  fill(SLX+15,SLY+28,4,100,0x3a424f); fill(SLX+15,SLY+128-v,4,v,acc); rbox(SLX+8,SLY+124-v,18,8,0xffffff); }
static void sl_drag(void){ int v=SLY+128-my; v=v<0?0:v>100?100:v; if(v!=vol_v||vol_m)vol_set(v); }
static int vol_wheel(int v){ if(!sl_hit()&&(my<H-PH||mx<W-134||mx>=W-106))return 0; vol_set(vol_v+(v>0?5:-5)); return 1; }
static void vol_icon(int x,int y){ if(!vol_i){vol_i=1;vol_read();} icon(x+6,y+6,vol_ic()); }
static int pb_w(void){ int n=0; for(int i=0;i<MAXW;i++)if(ws[i].used)n++; if(!n)return 120; int b=(W-140-164)/n-4; return b>150?150:b<48?48:b; }   // largura dos botoes de janela: encolhe p/ nao invadir a bandeja
static void draw_panel(void){ int y=H-PH; u32 pc=ui_barra==1?0x101114:ui_barra==2?0x363b44:ui_barra==3?mix(acc,0x1e232b,190):0x1e232b; fill(0,y,W,PH,pc); fill(0,y,W,1,0x3a424f);
  rbox(3,y+3,62,PH-6,menu_open&&menu_start?acc:0x2d343f);   /* so o menu Iniciar acende o botao (nao o de contexto) */ icon(7,y+6,IC_SYS); text(26,y+6,"Menu",0xffffff,-1,1);
  fill(66,y+4,1,PH-8,0x3a424f); fill(158,y+4,1,PH-8,0x3a424f); { static const u8 li[4]={IC_TERM,IC_FILES,IC_NOTES,IC_CALC}; for(int k=0;k<4;k++)icon(70+k*22,y+6,li[k]); }
  int x=164,bw=pb_w();
  for(int i=0;i<MAXW;i++)if(ws[i].used){ int f=(i==focus&&!ws[i].min); rbox(x,y+3,bw,PH-6,f?acc:ws[i].min?0x252a33:0x2d343f); if(ui_real&&!f&&!ws[i].min)rfill(x+5,y+PH-5,bw-10,2,mix(acc,0x2d343f,110)); char t[40]; tfit(t,ws[i].title,bw-30,40); icon(x+4,y+6,wicon(ws[i].type)); text(x+24,y+6,t,ws[i].min?0x909090:0xffffff,-1,1); x+=bw+4; }
  char b[12];clockstr(b,1); lf=pc; text(W-txw(b)-10,y+6,b,0xffffff,-1,1); wf_icon(W-104,y); vol_icon(W-134,y); }
static void draw_menu(void){ for(int L=0;L<menu_open;L++){ Mn*m=&mn[L]; fill(m->x,m->y,m->w,m->h,0x252a33); box(m->x,m->y,m->w,m->h,0x434c5a); int y=m->y+2,k=0;
  for(const MI*i=m->it;i->t;i++,k++){ int h=mih(i); if(SEP(i))fill(m->x+6,y+3,m->w-12,1,0x3a424f);
    else { if(k==m->sel)rbox(m->x+3,y,m->w-6,h,acc); else lf=0x252a33; icon(m->x+6,y+3,i->ic); text(m->x+28,y+3,i->t,0xffffff,-1,1); if(i->sub)text(m->x+m->w-16,y+3,">",0xffffff,-1,1); } y+=h; } } }
static const char*cur[]={"X          ","XX         ","X.X        ","X..X       ","X...X      ","X....X     ","X.....X    ","X......X   ","X.......X  ","X........X ","X.....XXXXX","X..X..X    ","X.X X..X   ","XX  X..X   ","X    X..X  ","     XX    "};
#define DIX(k) (dpx[k]-16)
#define DIY(k) (dpy[k])
static void ddmg(int k){ damage(DIX(k)-2,DIY(k)-2,68,58); }
static void snap(int k){ int mg=(W-48-64)/80,ng=(H-PH-52-24)/88,gx=(dpx[k]-64+40)/80,gy=(dpy[k]-24+44)/88,bx=0,by=0,bd=1<<30; if(mg<0)mg=0; if(ng<0)ng=0; if(gx>mg)gx=mg; if(gy>ng)gy=ng;
  for(int y=0;y<=ng;y++)for(int x=0;x<=mg;x++){ int u=0; for(int j=0;j<ND;j++)if(j!=k&&DOK(j)&&(dpx[j]-64)/80==x&&(dpy[j]-24)/88==y)u=1; if(u)continue; int d=(x-gx)*(x-gx)+(y-gy)*(y-gy); if(d<bd){bd=d;bx=x;by=y;} }
  ddmg(k); dpx[k]=64+bx*80; dpy[k]=24+by*88; ddmg(k); }
static int ox=-100,oy=-100,vfd=-1;
static void blit(int x0,int y0,int x1,int y1){ int hx=cuhot[ccur][0],hy=cuhot[ccur][1],bx=mx-hx; const unsigned*cd=cudat[ccur];
  int ax=x0,ay=y0,ex=x1,ey=y1,bk=0; if(fon){ bk=1-fpg; if(px0<x0)x0=px0; if(py0<y0)y0=py0; if(px1>x1)x1=px1; if(py1>y1)y1=py1; if(x0<0)x0=0; if(y0<0)y0=0; if(x1>W)x1=W; if(y1>H)y1=H; }   // pagina de tras: copia o sujo deste quadro + o do anterior
  u32*fbk=fb+bk*H*(PITCH/4);
  for(int y=y0;y<y1;y++){ u32*d=fbk+y*(PITCH/4)+x0,*s=scn+y*W+x0; unsigned n=x1-x0; u32 save[CS]; int r=y-(my-hy),in=r>=0&&r<CS;
    if(in)for(int c=0;c<CS;c++){int x=bx+c;if(x>=x0&&x<x1){ save[c]=scn[y*W+x]; u32 p=cd[r*CS+c]; u32 a=p>>24; if(a){ u32 g=save[c],o=0; for(int sh=0;sh<24;sh+=8){ u32 f=(p>>sh)&255,b=(g>>sh)&255; o|=((f*(a+1)+b*(255-a))>>8)<<sh; } scn[y*W+x]=o; } } }
    __asm__ volatile("rep movsl":"+D"(d),"+S"(s),"+c"(n)::"memory");
    if(in)for(int c=0;c<CS;c++){int x=bx+c;if(x>=x0&&x<x1)scn[y*W+x]=save[c];} }
  if(fon){ S3(54,vfd,0x4621,bk); fpg=bk; px0=ax; py0=ay; px1=ex; py1=ey; } }
