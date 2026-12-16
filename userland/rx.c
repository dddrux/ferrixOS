// rx: servidor grafico + gerenciador de janelas estilo Openbox + painel (rbox) + rxterm + rxclock num binario so.
// Freestanding i386, so syscalls Linux (int 0x80). Compilar com `make userland`.
typedef unsigned int u32; typedef unsigned char u8;
#include "icons.h"
#include "cursors.h"
static int ccur;
static long sc_f; // 6o argumento fica em variavel global (endereco absoluto): um "m" relativo a ebp quebrava o 2o xchg
static long sc(long n,long a,long b,long c,long d,long e,long f){ long r; sc_f=f;
  __asm__ volatile("xchg %7,%%ebp; int $0x80; xchg %7,%%ebp":"=a"(r):"0"(n),"b"(a),"c"(b),"d"(c),"S"(d),"D"(e),"m"(sc_f):"memory"); return r; }
#define S0(n) sc(n,0,0,0,0,0,0)
#define S1(n,a) sc(n,(long)(a),0,0,0,0,0)
#define S2(n,a,b) sc(n,(long)(a),(long)(b),0,0,0,0)
#define S3(n,a,b,c) sc(n,(long)(a),(long)(b),(long)(c),0,0,0)
void*memcpy(void*d,const void*s,unsigned n){void*r=d;__asm__ volatile("rep movsb":"+D"(d),"+S"(s),"+c"(n)::"memory");return r;}
void*memset(void*d,int c,unsigned n){void*r=d;__asm__ volatile("rep stosb":"+D"(d),"+c"(n):"a"(c):"memory");return r;}
void*memmove(void*d,const void*s,unsigned n){ u8*a=d;const u8*b=s; if(a<b||a>=b+n){ while(n--)*a++=*b++; } else { a+=n;b+=n; while(n--)*--a=*--b; } return d; }
static int slen(const char*s){int n=0;while(s[n])n++;return n;}
static int seq(const char*a,const char*b){while(*a&&*a==*b){a++;b++;}return *a==*b;}
static void scpy(char*d,const char*s,int max){int i=0;for(;i<max-1&&s[i];i++)d[i]=s[i];d[i]=0;}
static char*utoa(u32 v,char*o){char t[12];int n=0;do{t[n++]='0'+v%10;v/=10;}while(v);int i=0;while(n)o[i++]=t[--n];o[i]=0;return o;}

enum{T_TERM,T_CLOCK,T_ABOUT,T_NOTES,T_CALC,T_FILES,T_APPEAR,T_TASKS,T_GBA,T_INST}; enum{TH=20,PH=28,MAXW=10,TL=300,TC=100,MAXT=4};
static int W,H,PITCH; static u32*fb,*scn; static u8 font[4096];
static int cx0,cy0,cx1,cy1;                       // retangulo de recorte
static int dx0,dy0,dx1,dy1;                        // area suja (dx1<=dx0 = limpa)
static void damage(int x,int y,int w,int h){ int x1=x+w,y1=y+h; if(x<0)x=0; if(y<0)y=0; if(x1>W)x1=W; if(y1>H)y1=H; if(x1<=x||y1<=y)return;
  if(dx1<=dx0){dx0=x;dy0=y;dx1=x1;dy1=y1;return;} if(x<dx0)dx0=x; if(y<dy0)dy0=y; if(x1>dx1)dx1=x1; if(y1>dy1)dy1=y1; }
static u32 acc=0x4a6fa5; 
#define NACC 18
static const u32 accs[NACC]={0x4a6fa5,0x2563eb,0x0891b2,0x2f8f9d,0x0f766e,0x3b8f55,0x65a30d,0xa16207,0xc7782e,0xdc5a1f,0xa84a4a,0xbe123c,0xc2397a,0xa21caf,0x8a5fb5,0x5b4bd1,0x475569,0x7c5a43}; static int isacc(u32 c){for(int i=0;i<NACC;i++)if(c==accs[i])return 1;return 0;}
static int light,wp; static u32 lf; // tema claro; papel de parede (0=gradiente); ultimo fundo pintado (decide cor do texto branco)
static u32 th(u32 c){ if(!light||c==0||c==0xf4f4f0||c==0x202020||c==acc||isacc(c)||c==0xa84a4a||c==0x3b8f55||c==0x2f4468)return c;
  if(c==0x7fd0ff)return 0x1f6fa8; if(c==0x7fffff)return 0x1b7f8f; if(c==0x55ff55)return 0x1e7b34; if(c==0x6aa0ff)return 0x2a5fc0;
  int r=c>>16&255,g=c>>8&255,b=c&255,mx=r>g?r:g,mn=r<g?r:g; if(b>mx)mx=b; if(b<mn)mn=b; if(mx-mn>=0x30)return c;
  int v=(r+g+b)/3,L=255-v,o[3]={r-v+L,g-v+L,b-v+L}; for(int i=0;i<3;i++)o[i]=o[i]<0?0:o[i]>255?255:o[i]; return o[0]<<16|o[1]<<8|o[2]; }
static void rfill(int x,int y,int w,int h,u32 c){ int x1=x+w,y1=y+h; if(x<cx0)x=cx0; if(y<cy0)y=cy0; if(x1>cx1)x1=cx1; if(y1>cy1)y1=cy1;
  for(int j=y;j<y1;j++){u32*p=scn+j*W;for(int i=x;i<x1;i++)p[i]=c;} }
static void fill(int x,int y,int w,int h,u32 c){ lf=c; rfill(x,y,w,h,th(c)); }
static void gch(int x,int y,u8 ch,u32 fg,long bg,int s){ if(x>=cx1||y>=cy1||x+8*s<=cx0||y+16*s<=cy0)return; if(bg>=0)fill(x,y,8*s,16*s,bg);
  u32 f=fg; if(light)f=fg==0xffffff?((lf==acc||lf==0xa84a4a||lf==0x3b8f55||lf==0x2f4468)?0xffffff:0x15181c):th(fg);
  const u8*g=font+ch*16; for(int r=0;r<16;r++){u8 b=g[r];if(!b)continue;for(int c=0;c<8;c++)if(b&(0x80>>c))rfill(x+c*s,y+r*s,s,s,f);} }
static void text(int x,int y,const char*t,u32 fg,long bg,int s){ for(;*t;t++,x+=8*s)gch(x,y,(u8)*t,fg,bg,s); }
static void box(int x,int y,int w,int h,u32 c){ fill(x,y,w,1,c);fill(x,y+h-1,w,1,c);fill(x,y,1,h,c);fill(x+w-1,y,1,h,c); }

// ---------- icones (paleta de 32 cores ARGB + 16x16 indices, 384 bytes cada) ----------
extern const u8 icons_bin[];
__asm__(".pushsection .rodata\n.balign 4\n.globl icons_bin\nicons_bin:\n.incbin \"userland/icons.bin\"\n.popsection");
static void icon_s(int x,int y,int id,int s){ const u32*pal=(const u32*)(icons_bin+id*384); const u8*ix=icons_bin+id*384+128;
  for(int j=0;j<16*s;j++){ int yy=y+j; if(yy<cy0||yy>=cy1)continue; for(int i=0;i<16*s;i++){ int xx=x+i; if(xx<cx0||xx>=cx1)continue;
    u32 c=pal[ix[j/s*16+i/s]],a=c>>24; if(!a)continue; u32*d=scn+yy*W+xx; if(a==255){*d=c&0xffffff;continue;} u32 o=*d,b=255-a;
    *d=((((c>>16&255)*a+(o>>16&255)*b)/255)<<16)|((((c>>8&255)*a+(o>>8&255)*b)/255)<<8)|(((c&255)*a+(o&255)*b)/255); } } }
#define icon(x,y,id) icon_s(x,y,id,1)
extern const u8 icons32_bin[];
__asm__(".pushsection .rodata\n.balign 4\n.globl icons32_bin\nicons32_bin:\n.incbin \"userland/icons32.bin\"\n.popsection");
static void icon32(int x,int y,int id){ const u32*pal=(const u32*)(icons32_bin+id*1280); const u8*ix=icons32_bin+id*1280+256;
  for(int j=0;j<32;j++){ int yy=y+j; if(yy<cy0||yy>=cy1)continue; for(int i=0;i<32;i++){ int xx=x+i; if(xx<cx0||xx>=cx1)continue;
    u32 c=pal[ix[j*32+i]],a=c>>24; if(!a)continue; u32*d=scn+yy*W+xx; if(a==255){*d=c&0xffffff;continue;} u32 o=*d,b=255-a;
    *d=((((c>>16&255)*a+(o>>16&255)*b)/255)<<16)|((((c>>8&255)*a+(o>>8&255)*b)/255)<<8)|(((c&255)*a+(o&255)*b)/255); } } }

// ---------- teclado: US e ABNT2 (codigos evdev) ----------
static char kmap[2][2][128]; static int abnt2=1;
static void kset(int l,int sh,int first,const char*s){ for(int i=0;s[i];i++)kmap[l][sh][first+i]=s[i]; }
static void kinit(void){
  const char*d1="1234567890-=",*d2="!@#$%^&*()_+";
  kset(0,0,2,d1);kset(0,1,2,d2);kset(0,0,16,"qwertyuiop[]");kset(0,1,16,"QWERTYUIOP{}");
  kset(0,0,30,"asdfghjkl;'`");kset(0,1,30,"ASDFGHJKL:\"~");kset(0,0,43,"\\zxcvbnm,./");kset(0,1,43,"|ZXCVBNM<>?");
  kset(1,0,2,d1);kset(1,1,2,"!@#$%\"&*()_+");kset(1,0,16,"qwertyuiop'[");kset(1,1,16,"QWERTYUIOP`{");
  kset(1,0,30,"asdfghjkl\x87~'");kset(1,1,30,"ASDFGHJKL\x80^\"");kset(1,0,43,"]zxcvbnm,.;");kset(1,1,43,"}ZXCVBNM<>:");
  kmap[1][0][86]='\\';kmap[1][1][86]='|';kmap[1][0][89]='/';kmap[1][1][89]='?';
  for(int l=0;l<2;l++){kmap[l][0][57]=kmap[l][1][57]=' ';kmap[l][0][53+0]=kmap[l][0][53];} }
static int shift,ctrl,alt,altgr,caps;

// ---------- janelas ----------
typedef struct{int used,x,y,w,h,type,min,max,sx,sy,sw,sh,ti;char title[24];}Win;
typedef struct{char l[TL][TC];unsigned char pl[TL];int n,cx,pc;char cwd[96];unsigned short co[TL][TC],col;int es,ep,e38;}Term; static int uid_;
static const char*home_(void){return uid_==0?"/root":"/home/live";}
static Win ws[MAXW]; static int zo[MAXW],nz,focus=-1; static Term tm[MAXT]; static int quit_req;
static int mx,my; static int menu_open;       // menu_open = niveis abertos (0 fechado, 1 raiz, 2 raiz+submenu)
enum{A_NONE,A_TERM,A_CLOCK,A_ABOUT,A_KBD,A_QUIT,A_FILES,A_NOTES,A_CALC,A_WMAX,A_WMIN,A_WCLOSE,A_THEME,A_WP0,A_APPEAR=A_WP0+8,A_TASKS,A_GBA,A_GBA2};
static int mwin,dk=-1,tw=-1; static long dt,tl;
typedef struct{const char*t;int ic,act;const void*sub;}MI; typedef struct{const MI*it;int x,y,w,h,sel;}Mn; static Mn mn[2];
#define SEP(m) ((m)->t[0]=='-'&&!(m)->t[1])
static int mih(const MI*m){return SEP(m)?7:22;}
static int wicon(int t){return t==T_TERM?IC_TERM:t==T_CLOCK?IC_CLOCK:t==T_NOTES?IC_NOTES:t==T_CALC?IC_CALC:t==T_FILES?IC_FILES:t==T_APPEAR?IC_SYS:t==T_TASKS?IC_TASKS:IC_ABOUT;}
static const MI m_acc[]={{"Notas",IC_NOTES,A_NOTES,0},{"Calculadora",IC_CALC,A_CALC,0},{"Relogio",IC_CLOCK,A_CLOCK,0},{0}};
static const MI m_sys[]={{"Terminal",IC_TERM,A_TERM,0},{"Arquivos",IC_FILES,A_FILES,0},{"Gerenciador de Tarefas",IC_TASKS,A_TASKS,0},{0}};
static const MI m_win[]={{"Maximizar/Restaurar",IC_UP,A_WMAX,0},{"Minimizar",IC_BACK,A_WMIN,0},{"-",0,0,0},{"Fechar",IC_DEL,A_WCLOSE,0},{0}};
// menu do botao direito no app de arquivos (acoes 150..155)
static const MI m_file[]={{"Abrir",IC_FILES,150,0},{"-",0,0,0},{"Copiar   Ctrl+C",IC_FILE,151,0},{"Recortar Ctrl+X",IC_FILE,152,0},{"Colar    Ctrl+V",IC_NEWDIR,153,0},{"-",0,0,0},{"Renomear    F2",IC_FILE,156,0},{"Excluir",IC_DEL,154,0},{"Nova pasta",IC_NEWDIR,155,0},{0}};
static const u8 dic[3]={IC32_HOME,IC32_TERM,IC32_NOTES}; static int dpx[3]={64,64,64},dpy[3]={24,112,200},dsel=-1,dmv; static const char*dlb[3]={"Home","Terminal","Notas"};
static const MI m_gba[]={{"Sonic Advance",IC_ACC,A_GBA,0},{"Sonic Advance 2",IC_ACC,A_GBA2,0},{0}};
static const MI m_root[]={{"Terminal",IC_TERM,A_TERM,0},{"Arquivos",IC_FILES,A_FILES,0},{"Notas",IC_NOTES,A_NOTES,0},{"Calculadora",IC_CALC,A_CALC,0},{"GBA",IC_ACC,0,m_gba},{"-",0,0,0},
 {"Acessorios",IC_ACC,0,m_acc},{"Sistema",IC_UTIL,0,m_sys},{"Ajustes",IC_SYS,A_APPEAR,0},{"-",0,0,0},{"Sair do X",IC_EXIT,A_QUIT,0},{0}};
static long ms(void); static int bl=1;
static u32 now(void){return (u32)S1(13,0);}
static void two(char*o,int v){o[0]='0'+v/10%10;o[1]='0'+v%10;}
static void clockstr(char*o,int secs){u32 t=now();o[0]=0;two(o,t/3600%24);o[2]=':';two(o+3,t/60%60);if(secs){o[5]=':';two(o+6,t%60);o[8]=0;}else o[5]=0;}

static void tnl(Term*t){ if(t->n==TL){memmove(t->l,t->l+1,(TL-1)*TC);memmove(t->pl,t->pl+1,TL-1);memmove(t->co,t->co+1,(TL-1)*sizeof t->co[0]);t->n--;} memset(t->l[t->n],0,TC);memset(t->co[t->n],0,sizeof t->co[0]);t->pl[t->n]=0;t->n++;t->cx=0; }
// cores ANSI: ESC[0m, 30-37, 90-97 e 38;5;N (256 cores). co[][] guarda indice+1 (0 = cor padrao).
static void sgr(Term*t,int v){ if(t->e38==1){t->e38=v==5?2:0;return;} if(t->e38==2){t->col=(v&255)+1;t->e38=0;return;}
  if(v==38)t->e38=1; else if(v==0||v==39)t->col=0; else if(v>=30&&v<=37)t->col=v-30+1; else if(v>=90&&v<=97)t->col=v-90+9; }
static void tc(Term*t,int c){ if(c==27){t->es=1;return;} if(t->es==1){t->es=c=='['?2:0;t->ep=0;t->e38=0;return;}
  if(t->es){ if(c>='0'&&c<='9'){if(t->ep<1000)t->ep=t->ep*10+c-'0';return;} if(c==';'){sgr(t,t->ep);t->ep=0;return;} if(c=='m')sgr(t,t->ep); t->es=0;return; }
  if(c=='\n'){tnl(t);return;} if(t->cx>=78)tnl(t); t->co[t->n-1][t->cx]=t->col; t->l[t->n-1][t->cx++]=(char)c; }
static u32 pal256(int i){ static const u32 b[16]={0x5c6370,0xe06c75,0x98c379,0xe5c07b,0x61afef,0xc678dd,0x56b6c2,0xd0d0d0,0x8a919e,0xff7b86,0xb5e890,0xffd98a,0x7cc4ff,0xe29cff,0x70e0ee,0xffffff};
  if(i<16)return b[i]; if(i>=232){u32 g=8+(i-232)*10;return g*0x010101;} i-=16; static const u8 l[6]={0,95,135,175,215,255}; return l[i/36]<<16|l[i/6%6]<<8|l[i%6]; }
static void ts(Term*t,const char*s){for(;*s;s++)tc(t,*s);}
static void tprompt(Term*t){ const char*h=home_(),*c=t->cwd; int i=0; while(h[i]&&c[i]==h[i])i++;
  ts(t,uid_==0?"root":uid_==1000?"live":"user");ts(t,"@ferrix:");
  if(!h[i]&&(!c[i]||c[i]=='/')){ts(t,"~");ts(t,c+i);} else ts(t,c);
  ts(t,uid_==0?"# ":"$ ");t->pc=t->cx;t->pl[t->n-1]=t->pc; }
static int add_win(int type); static int app_init(Win*w,int type);
static void close_win(int i);
static void raise_win(int i){ int p=-1;for(int k=0;k<nz;k++)if(zo[k]==i)p=k; if(p<0)return; for(int k=p;k<nz-1;k++)zo[k]=zo[k+1]; zo[nz-1]=i; }
static void wdamage(int i){Win*w=&ws[i];damage(w->x,w->y,w->w,w->h);}
static void set_focus(int i){ if(focus==i)return; if(focus>=0&&ws[focus].used)wdamage(focus); focus=i; if(i>=0){raise_win(i);wdamage(i);} }
static void focus_top(void){ for(int k=nz-1;k>=0;k--)if(!ws[zo[k]].min){set_focus(zo[k]);return;} focus=-1; }
// emulador em janela: o gba grava cada quadro em /tmp/gba.fb e le as teclas de /tmp/gba.keys
static const char*grom="/home/live/sonic1.gba"; static u32 gbuf[240*160]; static long gpid; static int gfd=-1,gkfd=-1; static unsigned short gkeys;
static void gba_send(void){ if(gkfd>=0){ S3(19,gkfd,0,0); S3(4,gkfd,&gkeys,2); } }
static int gba_start(void){ static char*av[]={"gba","-w",0,0},*ev[]={0}; av[2]=(char*)grom;
  if(gpid>0)return -1;
  gfd=S3(5,"/tmp/gba.fb",0x242,0644); gkfd=S3(5,"/tmp/gba.keys",0x242,0644); if(gfd<0||gkfd<0)return -1;
  gkeys=0; gba_send(); memset(gbuf,0,sizeof gbuf);
  gpid=S0(2); if(gpid==0){ long r=S2(5,av[2],0); if(r<0)av[2]="/home/live/demo.gba"; else S1(6,r);
    S3(11,"/home/live/gba",av,ev); S3(11,"/bin/gba",av,ev); S1(1,127); }
  return gpid>0?0:-1; }
static void gba_stop(void){ gkeys=0x8000; gba_send(); }
static int add_win(int type){
  if(type==T_APPEAR||type==T_TASKS||type==T_GBA)for(int k=0;k<MAXW;k++)if(ws[k].used&&ws[k].type==type){ ws[k].min=0; set_focus(k); wdamage(k); return k; }
  int i=-1;for(int k=0;k<MAXW;k++)if(!ws[k].used){i=k;break;} if(i<0)return -1; Win*w=&ws[i]; memset(w,0,sizeof*w);
  int n=nz; w->used=1;w->type=type;w->x=40+(n%8)*28;w->y=30+(n%8)*24;
  if(type==T_TERM){ int ti=-1; for(int t=0;t<MAXT;t++){int u=0;for(int k=0;k<MAXW;k++)if(ws[k].used&&ws[k].type==T_TERM&&ws[k].ti==t)u=1; if(!u){ti=t;break;}}
    if(ti<0){w->used=0;return -1;} w->ti=ti;w->w=8*80+4+4;w->h=TH+16*24+8;scpy(w->title,"rxterm",24);
    Term*t=&tm[ti];memset(t,0,sizeof*t);t->n=1;S1(12,home_());S2(183,t->cwd,sizeof t->cwd);if(!t->cwd[0])scpy(t->cwd,"/",96);
    ts(t,"Ferrix rx terminal. Digite 'help'.\n");tprompt(t); }
  else if(type==T_GBA){ if(gba_start()<0){w->used=0;return -1;} w->w=480+4;w->h=TH+320+2;scpy(w->title,"GBA",24); }
  else if(type==T_CLOCK){w->w=300;w->h=TH+110;scpy(w->title,"rxclock",24);}
  else if(type>=T_NOTES){ if(app_init(w,type)<0){w->used=0;return -1;} }
  else {w->w=360;w->h=TH+150;scpy(w->title,"Sobre o rx",24);}
  zo[nz++]=i; set_focus(i); wdamage(i); return i; }
static void close_win(int i){ if(ws[i].type==T_GBA)gba_stop(); wdamage(i);ws[i].used=0; int p=0;for(int k=0;k<nz;k++)if(zo[k]!=i)zo[p++]=zo[k]; nz=p; if(focus==i){focus=-1;focus_top();} }

// ---------- comandos do rxterm ----------
static void tnum(Term*t,u32 v){char b[12];ts(t,utoa(v,b));}
static int ftint(const char*n){ const char*e=0; for(;*n;n++)if(*n=='.')e=n+1; if(!e)return 0;
  if(seq(e,"png")||seq(e,"jpg")||seq(e,"ppm")||seq(e,"bmp"))return 14; if(seq(e,"wav")||seq(e,"mp3"))return 15;
  if(seq(e,"tar")||seq(e,"fpk")||seq(e,"zip"))return 10; if(seq(e,"sh")||seq(e,"ko")||seq(e,"elf"))return 11; if(seq(e,"txt")||seq(e,"md"))return 12; return 0; }
static void cmd_ls(Term*t,const char*p){ long fd=S2(5,p,0x10000); if(fd<0){ts(t,"ls: erro ao abrir\n");return;}
  static char buf[2048]; int col=0; long n; while((n=S3(220,fd,buf,sizeof buf))>0){ for(int o=0;o<n;){ int rl=*(unsigned short*)(buf+o+16); char*nm=buf+o+19; u8 ty=buf[o+18]; o+=rl;
    if(nm[0]=='.'&&(!nm[1]||(nm[1]=='.'&&!nm[2])))continue; int l=slen(nm)+(ty==4)+2; if(col+l>76){tc(t,'\n');col=0;} t->col=ty==4?13:ftint(nm); ts(t,nm);if(ty==4)tc(t,'/'); t->col=0; ts(t,"  ");col+=l; } }
  if(col)tc(t,'\n'); S1(6,fd); }
static void cmd_cat(Term*t,const char*p){ long fd=S2(5,p,0); if(fd<0){ts(t,"cat: arquivo nao encontrado\n");return;} char b[256];long n;
  while((n=S3(3,fd,b,sizeof b))>0)for(int i=0;i<n;i++){u8 c=b[i];tc(t,(c=='\n'||c==27||(c>=32&&c<127))?c:'.');} t->es=0;t->col=0; if(t->cx)tc(t,'\n'); S1(6,fd); }
static void run_cmd(Term*t,char*line){
  { char*p=line; while(*p==' ')p++; if(p[0]=='s'&&p[1]=='u'&&p[2]=='d'&&p[3]=='o'&&(p[4]==' '||!p[4])){ p+=4; while(*p==' ')p++; if(!*p){ ts(t,"uso: sudo comando [args]\n"); return; }
      if(uid_==0){ run_cmd(t,p); return; } if(S1(496,1)<0){ ts(t,"sudo: sem permissao\n"); return; } run_cmd(t,p); S1(496,0); return; } }
  char*av[8];int ac=0;for(char*p=line;*p&&ac<8;){while(*p==' ')p++;if(!*p)break;av[ac++]=p;while(*p&&*p!=' ')p++;if(*p)*p++=0;} if(!ac)return;
  S1(12,t->cwd); const char*c=av[0];
  if(seq(c,"help"))ts(t,"help sudo cores clear echo pwd cd ls cat mkdir rm touch date uname uptime term clock files notes calc about exit\n");
  else if(seq(c,"clear")){t->n=0;tnl(t);}
  else if(seq(c,"echo")){for(int i=1;i<ac;i++){ts(t,av[i]);if(i<ac-1)tc(t,' ');}tc(t,'\n');}
  else if(seq(c,"cores")){ for(int i=0;i<256;i++){ t->col=i+1; tc(t,'#'); tc(t,'#'); if(i==15||(i>15&&(i-15)%36==0))tc(t,'\n'); } t->col=0; tc(t,'\n'); }
  else if(seq(c,"pwd")){ts(t,t->cwd);tc(t,'\n');}
  else if(seq(c,"cd")){ const char*d=ac>1?av[1]:home_(); if(S1(12,d)<0)ts(t,"cd: diretorio invalido\n"); else S2(183,t->cwd,sizeof t->cwd); }
  else if(seq(c,"ls"))cmd_ls(t,ac>1?av[1]:".");
  else if(seq(c,"cat")){ if(ac<2)ts(t,"uso: cat arquivo\n"); else cmd_cat(t,av[1]); }
  else if(seq(c,"mkdir")){ if(ac<2||S1(39,av[1])<0)ts(t,"mkdir: falhou\n"); }
  else if(seq(c,"rm")){ if(ac<2||S1(10,av[1])<0)ts(t,"rm: falhou\n"); }
  else if(seq(c,"touch")){ if(ac<2)ts(t,"uso: touch arquivo\n"); else { long f=S3(5,av[1],0x41,0644); if(f<0)ts(t,"touch: falhou\n"); else S1(6,f);} }
  else if(seq(c,"date")){char b[12];clockstr(b,1);ts(t,b);tc(t,'\n');}
  else if(seq(c,"uname")){ts(t,"Ferrix i686 (rx)\n");}
  else if(seq(c,"uptime")){ char b[24]; long ts_[2]; S2(265,0,ts_); tnum(t,ts_[0]);ts(t," segundos\n"); (void)b; }
  else if(seq(c,"term")||seq(c,"xterm"))add_win(T_TERM);
  else if(seq(c,"clock"))add_win(T_CLOCK);
  else if(seq(c,"files"))add_win(T_FILES); else if(seq(c,"notes"))add_win(T_NOTES); else if(seq(c,"calc"))add_win(T_CALC);
  else if(seq(c,"about")){ int k=add_win(T_APPEAR); if(k>=0)ws[k].ti=5; }
  else if(seq(c,"exit"))t->pc=-1;
  else {ts(t,c);ts(t,": comando nao encontrado\n");} }
static void term_key(int wi,int code){ Win*w=&ws[wi]; Term*t=&tm[w->ti];
  if(code==28){ char line[TC];int n=t->cx-t->pc;if(n<0)n=0; memcpy(line,t->l[t->n-1]+t->pc,n);line[n]=0; tnl(t); run_cmd(t,line); if(t->pc==-1){close_win(wi);return;} tprompt(t); }
  else if(code==14){ if(t->cx>t->pc){t->cx--;t->l[t->n-1][t->cx]=0;} }
  else { int ch=kmap[abnt2][shift][code]; if(altgr&&abnt2){ if(code==16)ch='/'; else if(code==17)ch='?'; }
    if(caps&&ch>='a'&&ch<='z')ch-=32; else if(caps&&ch>='A'&&ch<='Z')ch+=32;
    if(ctrl){ if(ch=='l'||ch=='L'){t->n=0;tnl(t);tprompt(t);} else if(ch=='c'||ch=='C'){tc(t,'^');tc(t,'C');tnl(t);tprompt(t);} else ch=0; }
    if(ch&&t->cx<TC-3)tc(t,ch); }
  wdamage(wi); }

// ---------- apps: Notas, Calculadora, Arquivos ----------
static long ms(void);
static void scat(char*d,const char*s,int max){ int i=slen(d); scpy(d+i,s,max-i); }
static const char*bname(const char*p){ const char*b=p; for(;*p;p++)if(*p=='/')b=p+1; return b; }
static int slot(int type,int max){ for(int t=0;t<max;t++){int u=0;for(int k=0;k<MAXW;k++)if(ws[k].used&&ws[k].type==type&&ws[k].ti==t)u=1; if(!u)return t;} return -1; }
static int kchar(int code){ if(code>=128)return 0; int ch=kmap[abnt2][shift][code]; if(altgr&&abnt2){ if(code==16)ch='/'; else if(code==17)ch='?'; }
  if(caps&&ch>='a'&&ch<='z')ch-=32; else if(caps&&ch>='A'&&ch<='Z')ch+=32; return ch; }
static const char*pend;
// Notas
#define NB 6000
typedef struct{char b[NB];int n,cur,top,dirty;char path[96];}Note; static Note nt[2];
static int ncols(Win*w){int c=(w->w-12)/8;return c<8?8:c;}
static int nrows(Win*w){int r=(w->h-TH-48)/16;return r<1?1:r;}
static void note_load(Note*N){ N->n=N->cur=N->top=N->dirty=0; long fd=S2(5,N->path,0); if(fd<0)return; long r; while(N->n<NB-1&&(r=S3(3,fd,N->b+N->n,NB-1-N->n))>0)N->n+=r; S1(6,fd); for(int i=0;i<N->n;i++)if(N->b[i]=='\r')N->b[i]=' '; }
static int note_save(Note*N){ long fd=S3(5,N->path,0x241,0644); if(fd<0)return -1; int ok=S3(4,fd,N->b,N->n)==N->n; S1(6,fd); if(ok)N->dirty=0; return ok?0:-1; }
static void note_title(Win*w){ Note*N=&nt[w->ti]; scpy(w->title,bname(N->path),22); if(N->dirty)scat(w->title,"*",24); }
static void nxy(Note*N,int cols,int idx,int*R,int*C){ int r=0,c=0; for(int i=0;i<idx;i++){ if(N->b[i]=='\n'){r++;c=0;} else { if(c>=cols){r++;c=0;} c++; } } if(c>=cols){r++;c=0;} *R=r;*C=c; }
static int nmove(Note*N,int cols,int tr,int tc){ int r=0,c=0,best=-1; for(int i=0;i<=N->n;i++){ int rr=r,cc=c; if(cc>=cols){rr++;cc=0;} if(rr==tr&&cc<=tc)best=i; if(rr>tr||i==N->n)break;
  if(N->b[i]=='\n'){r++;c=0;} else { if(c>=cols){r++;c=0;} c++; } } return best; }
static void note_ins(Note*N,int ch){ if(N->n>=NB-1)return; memmove(N->b+N->cur+1,N->b+N->cur,N->n-N->cur); N->b[N->cur++]=ch; N->n++; N->dirty=1; }
static void note_del(Note*N,int at){ if(at<0||at>=N->n)return; memmove(N->b+at,N->b+at+1,N->n-at-1); N->n--; N->dirty=1; if(N->cur>at)N->cur--; }
static void note_vis(Win*w){ Note*N=&nt[w->ti]; int R,C,rows=nrows(w); nxy(N,ncols(w),N->cur,&R,&C); if(R<N->top)N->top=R; if(R>=N->top+rows)N->top=R-rows+1; if(N->top<0)N->top=0; }
static void dnotes(Win*w,int cx,int cy,int cw,int ch){ Note*N=&nt[w->ti]; int f=(focus>=0&&w==&ws[focus]),cols=ncols(w),rows=nrows(w),R,C;
  fill(cx,cy,cw,24,0x2b313a); icon(cx+8,cy+4,IC_FILE); icon(cx+36,cy+4,IC_OPEN); icon(cx+64,cy+4,IC_SAVE);
  fill(cx,cy+24,cw,ch-42,light?0xf4f4f0:0x1b1f26); fill(cx,cy+23,cw,1,acc); nxy(N,cols,N->cur,&R,&C); int r=0,c=0;
  for(int i=0;i<N->n;i++){ char k=N->b[i]; if(k=='\n'){r++;c=0;continue;} if(c>=cols){r++;c=0;} if(r>=N->top+rows)break; if(r>=N->top)gch(cx+4+c*8,cy+26+(r-N->top)*16,(u8)k,light?0x202020:0xd8dde3,-1,1); c++; }
  if(f&&R>=N->top&&R<N->top+rows)fill(cx+4+C*8,cy+26+(R-N->top)*16,2,16,light?acc:((acc>>1)&0x7f7f7f)+0x7f7f7f);
  fill(cx,cy+ch-18,cw,18,0x262a31); char p[48]; scpy(p,N->path,(cw-150)/8<48?(cw-150)/8:48); text(cx+6,cy+ch-17,p,0xb0c0d0,-1,1);
  char s[28],t[12]; scpy(s,"Ln ",28); scat(s,utoa(R+1,t),28); scat(s," Col ",28); scat(s,utoa(C+1,t),28); text(cx+cw-8*slen(s)-6,cy+ch-17,s,0xb0c0d0,-1,1); }
// Calculadora (inteiros com 3 casas decimais, sem libgcc)
typedef struct{int acc,op,fresh;char ent[16];}Calc; static Calc cl[2];
static const struct{char k;u8 r,c,s;const char*l;}cb[]={{'C',0,0,1,"C"},{'<',0,1,1,"<"},{'N',0,2,1,"+/-"},{'/',0,3,1,"/"},{'7',1,0,1,"7"},{'8',1,1,1,"8"},{'9',1,2,1,"9"},{'*',1,3,1,"*"},
 {'4',2,0,1,"4"},{'5',2,1,1,"5"},{'6',2,2,1,"6"},{'-',2,3,1,"-"},{'1',3,0,1,"1"},{'2',3,1,1,"2"},{'3',3,2,1,"3"},{'+',3,3,1,"+"},{'0',4,0,1,"0"},{'.',4,1,1,"."},{'=',4,2,2,"="}};
static int cparse(const char*s){ int neg=0,v=0,fr=0,fd=0; if(*s=='-'){neg=1;s++;} for(;*s&&*s!='.';s++)v=v*10+(*s-'0'); if(*s=='.')for(s++;*s&&fd<3;s++,fd++)fr=fr*10+(*s-'0'); while(fd<3){fr*=10;fd++;} v=v*1000+fr; return neg?-v:v; }
static void cfmt(int v,char*o){ int neg=v<0,n=0; u32 u=neg?-(u32)v:(u32)v; char t[12]; if(neg)o[n++]='-'; utoa(u/1000,t); for(int i=0;t[i];i++)o[n++]=t[i]; u32 f=u%1000;
  if(f){ char d[3]={'0'+f/100,'0'+f/10%10,'0'+f%10}; int l=3; while(l>0&&d[l-1]=='0')l--; o[n++]='.'; for(int i=0;i<l;i++)o[n++]=d[i]; } o[n]=0; }
static int muldiv(u32 a,u32 b,u32 c,u32*r){ u32 hi,lo; __asm__("mull %3":"=a"(lo),"=d"(hi):"0"(a),"r"(b):"cc"); if(hi>=c)return 0; __asm__("divl %4":"=a"(*r),"=d"(hi):"0"(lo),"1"(hi),"r"(c):"cc"); return 1; }
static int capply(int a,int op,int b,int*err){ int r;
  if(op=='+'){ if(__builtin_add_overflow(a,b,&r))*err=1; return r; } if(op=='-'){ if(__builtin_sub_overflow(a,b,&r))*err=1; return r; }
  u32 ua=a<0?-(u32)a:(u32)a,ub=b<0?-(u32)b:(u32)b,q=0; int neg=(a<0)!=(b<0);
  if(op=='*'){ if(!muldiv(ua,ub,1000,&q)||q>0x7fffffff){*err=1;return 0;} } else { if(!b||!muldiv(ua,1000,ub,&q)||q>0x7fffffff){*err=1;return 0;} }
  return neg?-(int)q:(int)q; }
static void cpress(Calc*c,int k){ int err=0;
  if(c->ent[0]=='E'){ c->acc=c->op=0;c->fresh=1;scpy(c->ent,"0",16); }
  if((k>='0'&&k<='9')||k=='.'){ if(c->fresh){c->ent[0]=0;c->fresh=0;} int l=slen(c->ent),dot=-1,neg=c->ent[0]=='-'; for(int i=0;i<l;i++)if(c->ent[i]=='.')dot=i;
    if(k=='.'){ if(dot>=0)return; if(l==neg)c->ent[l++]='0'; c->ent[l++]='.'; c->ent[l]=0; return; }
    if(dot>=0?l-dot-1>=3:l-neg>=6)return; if(dot<0&&l-neg==1&&c->ent[neg]=='0')l--; c->ent[l++]=k; c->ent[l]=0; return; }
  if(k=='+'||k=='-'||k=='*'||k=='/'){ if(!c->op||!c->fresh){ int v=cparse(c->ent); c->acc=c->op?capply(c->acc,c->op,v,&err):v; } c->op=k; c->fresh=1; if(err){scpy(c->ent,"Erro",16);return;} cfmt(c->acc,c->ent); return; }
  if(k=='='){ if(c->op&&!c->fresh)c->acc=capply(c->acc,c->op,cparse(c->ent),&err); else if(!c->op)c->acc=cparse(c->ent); c->op=0;c->fresh=1; if(err){scpy(c->ent,"Erro",16);return;} cfmt(c->acc,c->ent); return; }
  if(k=='C'){c->acc=c->op=0;c->fresh=1;scpy(c->ent,"0",16);}
  else if(k=='<'){ if(c->fresh)return; int l=slen(c->ent); if(l)c->ent[--l]=0; if(!l||(l==1&&c->ent[0]=='-'))scpy(c->ent,"0",16); }
  else if(k=='N'){ if(c->ent[0]=='-')memmove(c->ent,c->ent+1,slen(c->ent)); else if(!(c->ent[0]=='0'&&!c->ent[1])&&slen(c->ent)<14){ memmove(c->ent+1,c->ent,slen(c->ent)+1); c->ent[0]='-'; } c->fresh=0; } }
static void dcalc(Win*w,int cx,int cy,int cw,int ch){ Calc*c=&cl[w->ti]; fill(cx,cy,cw,ch,0x232a35); fill(cx+6,cy+6,cw-12,38,0x101418); box(cx+6,cy+6,cw-12,38,0x4a5160);
  text(cx+cw-12-slen(c->ent)*16-2,cy+13,c->ent,0xffffff,-1,2);
  for(unsigned i=0;i<sizeof cb/sizeof*cb;i++){ int bx=cx+6+cb[i].c*58,by=cy+50+cb[i].r*38,bw=54+(cb[i].s-1)*58,k=cb[i].k; u32 col=k=='C'?0xa84a4a:k=='='?0x3b8f55:(k=='+'||k=='-'||k=='*'||k=='/')?acc:0x39414d;
    fill(bx,by,bw,34,col); box(bx,by,bw,34,0x7d8896); int l=slen(cb[i].l); text(bx+(bw-l*8)/2,by+9,cb[i].l,0xffffff,-1,1); } }
// Arquivos
#define FN 80
typedef struct{char path[96],prev[96],st[40];char n[FN][64];u8 d[FN];int ne,sel,top;long last;int ren,arm;char rn[64],old[64];}Fm; static Fm fm[3];
static void fm_load(Fm*f){ f->ne=0;f->sel=-1;f->top=0;f->st[0]=0;f->ren=0;f->arm=-1; static char buf[2048];
  for(int pass=0;pass<2;pass++){ long fd=S2(5,f->path,0x10000); if(fd<0){scpy(f->st,"nao foi possivel abrir",40);return;} long n;
    while((n=S3(220,fd,buf,sizeof buf))>0)for(int o=0;o<n;){ int rl=*(unsigned short*)(buf+o+16); char*nm=buf+o+19; u8 ty=buf[o+18]; o+=rl;
      if(nm[0]=='.'&&(!nm[1]||(nm[1]=='.'&&!nm[2])))continue; if((ty==4)!=(pass==0))continue; if(f->ne<FN){scpy(f->n[f->ne],nm,64);f->d[f->ne++]=ty==4;} }
    S1(6,fd); } }
static void fm_go(Fm*f,const char*p){ char t[96]; scpy(t,p,96); scpy(f->prev,f->path,96); scpy(f->path,t,96); fm_load(f); }
static void fm_cd(Fm*f,const char*nm){ int l=slen(f->path); scpy(f->prev,f->path,96);
  if(seq(nm,"..")){ while(l>1&&f->path[l-1]!='/')l--; if(l>1)l--; f->path[l]=0; } else { if(l>1)f->path[l++]='/'; scpy(f->path+l,nm,96-l); } fm_load(f); }
static void fm_full(Fm*f,int k,char*o){ scpy(o,f->path,96); if(slen(o)>1)scat(o,"/",96); scat(o,f->n[k],96); }
static void fm_open(Fm*f,int k){ if(f->d[k]){fm_cd(f,f->n[k]);return;} static char t[96]; fm_full(f,k,t); pend=t; add_win(T_NOTES); }
// apaga arquivo ou pasta inteira: reabre a pasta a cada item, pois apagar muda as posicoes
static int rm_tree(const char*p,int depth){ long fd=S2(5,p,0); if(fd<0||depth>6)return -1; char buf[512]; long n=S3(220,fd,buf,sizeof buf);
  if(n<0){ S1(6,fd); return (int)S1(10,p); }
  while(n>0){ char c[96]; c[0]=0; for(int o=0;o<n;){ int rl=*(unsigned short*)(buf+o+16); char*nm=buf+o+19; o+=rl;
        if(nm[0]=='.'&&(!nm[1]||(nm[1]=='.'&&!nm[2])))continue; if(slen(p)+slen(nm)+2>96){S1(6,fd);return -1;} scpy(c,p,96); scat(c,"/",96); scat(c,nm,96); break; }
    if(!c[0]){ n=S3(220,fd,buf,sizeof buf); continue; }
    S1(6,fd); if(rm_tree(c,depth+1))return -1; fd=S2(5,p,0); if(fd<0)return -1; n=S3(220,fd,buf,sizeof buf); }
  S1(6,fd); return (int)S1(40,p); }
static void fm_del(Fm*f){ if(f->sel<0)return; char t[96]; fm_full(f,f->sel,t);
  if(f->d[f->sel]&&f->arm!=f->sel){ f->arm=f->sel; scpy(f->st,"apagar pasta e conteudo? repita Excluir",44); return; }
  int r=rm_tree(t,0); int sv=(int)S0(36); fm_load(f); scpy(f->st,r?"falhou (sem permissao?)":sv<0?"excluido; NAO salvo no pendrive":"excluido",40); }
static void fm_mkdir(Fm*f){ char t[96],nm[16]; for(int i=0;i<9;i++){ scpy(nm,"nova_pasta",16); if(i){char d[2]={'1'+i,0};scat(nm,d,16);} scpy(t,f->path,96); if(slen(t)>1)scat(t,"/",96); scat(t,nm,96);
    if(S1(39,t)>=0){ S0(36); fm_load(f); for(int k=0;k<f->ne;k++)if(seq(f->n[k],nm))f->sel=k; return; } } scpy(f->st,"mkdir falhou",40); }
// copiar / recortar / colar
static char clip[96]; static int clip_cut;
static const char*bname(const char*p);
static void fm_clip(Fm*f,int cut){ if(f->sel<0)return; fm_full(f,f->sel,clip); clip_cut=cut; scpy(f->st,cut?"recortado":"copiado",40); }
static int cpath(char*o,const char*d,const char*n){ if(slen(d)+slen(n)+2>96)return -1; scpy(o,d,96); if(slen(o)>1)scat(o,"/",96); scat(o,n,96); return 0; }
static int exists(const char*p){ long fd=S2(5,p,0); if(fd<0)return 0; S1(6,fd); return 1; }
static int copy_tree(const char*s,const char*d,int depth){ long in=S2(5,s,0); if(in<0||depth>6)return -1;
  char buf[512]; long n=S3(220,in,buf,sizeof buf); int r=0;
  if(n<0){ long out=S3(5,d,0x241,0644); if(out<0)r=-1; else { if(S3(187,out,in,0)<0)r=-1; S1(6,out); } }
  else { if(S1(39,d)<0)r=-1; while(!r&&n>0){ for(int o=0;o<n&&!r;){ int rl=*(unsigned short*)(buf+o+16); char*nm=buf+o+19; o+=rl;
        if(nm[0]=='.'&&(!nm[1]||(nm[1]=='.'&&!nm[2])))continue; char a[96],b[96]; if(cpath(a,s,nm)||cpath(b,d,nm))r=-1; else r=copy_tree(a,b,depth+1); } n=S3(220,in,buf,sizeof buf); } }
  S1(6,in); return r; }
// nome livre em `dir`: nome, nome(2), nome(3)... mantendo a extensao
static int free_name(char*o,const char*dir,const char*nm){ if(cpath(o,dir,nm))return -1; int dot=slen(nm); for(int i=slen(nm)-1;i>0;i--)if(nm[i]=='.'){dot=i;break;}
  for(int k=2;exists(o);k++){ if(k>9)return -1; char t[96],s[4]={'(',(char)('0'+k),')',0}; if(slen(nm)>60)return -1; scpy(t,nm,dot+1); scat(t,s,96); scat(t,nm+dot,96); if(cpath(o,dir,t))return -1; } return 0; }
static void fm_paste(Fm*f){ if(!clip[0]){scpy(f->st,"nada para colar",40);return;} char d[96]; const char*nm=bname(clip); int l=slen(clip),in=1; for(int i=0;i<l;i++)if(f->path[i]!=clip[i]){in=0;break;}
  if(in&&(f->path[l]=='/'||!f->path[l])){scpy(f->st,"destino dentro da propria pasta",40);return;}
  if(clip_cut){ char same[96]; if(!cpath(same,f->path,nm)&&seq(same,clip)){scpy(f->st,"ja esta aqui",40);return;} }
  int r=free_name(d,f->path,nm); if(!r)r=clip_cut?(int)S2(38,clip,d):copy_tree(clip,d,0); if(!r&&clip_cut)clip[0]=0;
  int sv=(int)S0(36); fm_load(f); scpy(f->st,r?"falhou ao colar":sv<0?"colado; NAO salvo no pendrive":"colado",40); }
static void fm_ren_show(Fm*f){ scpy(f->st,"nome: ",40); int l=slen(f->rn); scat(f->st,f->rn+(l>30?l-30:0),40); scat(f->st,"_",40); }
static void fm_ren(Fm*f){ if(f->sel<0)return; scpy(f->old,f->n[f->sel],64); scpy(f->rn,f->old,64); f->ren=1; fm_ren_show(f); }
static void fm_ren_key(Fm*f,int code){ int l=slen(f->rn),ch=kchar(code);
  if(code==1){ f->ren=0; f->st[0]=0; return; }
  if(code==14){ if(l)f->rn[l-1]=0; fm_ren_show(f); return; }
  if(code!=28){ if(ch>=32&&ch<127&&ch!='/'&&l<62){ f->rn[l]=ch; f->rn[l+1]=0; } fm_ren_show(f); return; }
  f->ren=0; if(seq(f->rn,f->old)){f->st[0]=0;return;} char a[96],b[96];
  if(!l||seq(f->rn,".")||seq(f->rn,"..")||cpath(a,f->path,f->old)||cpath(b,f->path,f->rn)){scpy(f->st,"nome invalido",40);return;}
  if(exists(b)){scpy(f->st,"ja existe esse nome",40);return;}
  int r=(int)S2(38,a,b); int sv=(int)S0(36); fm_load(f); scpy(f->st,r?"falhou ao renomear":sv<0?"renomeado; NAO salvo no pendrive":"renomeado",40); }
static void fm_menu(int a){ Win*w=&ws[mwin]; if(!w->used||w->type!=T_FILES)return; Fm*f=&fm[w->ti];
  if(a==150){ if(f->sel>=0)fm_open(f,f->sel); } else if(a==151)fm_clip(f,0); else if(a==152)fm_clip(f,1); else if(a==153)fm_paste(f); else if(a==154)fm_del(f); else if(a==156)fm_ren(f); else fm_mkdir(f);
  wdamage(mwin); }
static void dfiles(Win*w,int cx,int cy,int cw,int ch){ Fm*f=&fm[w->ti]; int rows=(ch-48)/20; if(f->top>f->ne-rows)f->top=f->ne-rows; if(f->top<0)f->top=0;
  fill(cx,cy,cw,ch,0x1c2530); fill(cx,cy,cw,28,0x2b313a); static const u8 tb[]={IC_BACK,IC_UP,IC_HOME,IC_NEWDIR,IC_DEL}; for(int i=0;i<5;i++)icon(cx+8+i*28,cy+6,tb[i]);
  fill(cx+148,cy+4,cw-154,20,0x101418); box(cx+148,cy+4,cw-154,20,0x4a5160); char p[64]; scpy(p,f->path,(cw-166)/8<64?(cw-166)/8:64); text(cx+154,cy+6,p,0xffffff,-1,1);
  fill(cx,cy+28,120,ch-46,0x232a35); static const char*sn[]={"Home","Sistema","Tmp"}; static const u8 si[]={IC_HOME,IC_DESK,IC_FILES};
  for(int i=0;i<3;i++){ icon(cx+8,cy+34+i*24,si[i]); text(cx+30,cy+34+i*24,sn[i],0xd0d8e0,-1,1); }
  for(int r=0;r<rows&&f->top+r<f->ne;r++){ int k=f->top+r,y=cy+30+r*20; if(k==f->sel)fill(cx+122,y,cw-122,20,acc); icon(cx+128,y+2,f->d[k]?IC_FILES:IC_FILE); text(cx+150,y+2,f->n[k],0xffffff,-1,1); }
  fill(cx,cy+ch-18,cw,18,0x262a31); char s[44],t[12]; if(f->st[0])scpy(s,f->st,44); else if(f->sel>=0)scpy(s,f->n[f->sel],44); else { scpy(s,utoa(f->ne,t),44); scat(s," itens",44); } text(cx+6,cy+ch-17,s,0xb0c0d0,-1,1); }
static void cfg_load(void); static void tasks_refresh(int tab);
// ---------- instalador ----------
static int ilive,istep,idisk,ipct=100,iblk,iprog,imib[4];
static const char*isteps[]={"Bem-vindo","Disco","Particao","Resumo","Instalar","Fim"};
static void iopen(void){ istep=0;idisk=-1;ipct=100;for(int k=0;k<4;k++){long r=S3(500,0,k,0);imib[k]=r>0?r:0;if(imib[k]&&idisk<0)idisk=k;} }
static void inext(void){ if(istep==4)return; if(istep==5){istep=0;return;} if(istep>=1&&idisk<0)return; istep++; if(istep==4){iblk=0;iprog=0;} }
static void itick(void){ long r=S3(500,1,idisk,iblk|(ipct<<24)); iblk++; if(r<0||r>100){iprog=-1;istep=5;} else {iprog=r;if(r==100)istep=5;} }
static void dinst(int cx,int cy,int cw,int ch){ char b[12]; int x=cx+166;
  fill(cx,cy,cw,ch,0x1c2530); fill(cx,cy,150,ch,0x14202e); icon32(cx+59,cy+18,IC_SYS);
  for(int k=0;k<6;k++){ if(k==istep)fill(cx,cy+72+k*28,150,26,acc); text(cx+16,cy+77+k*28,isteps[k],k==istep?0xffffff:0xb0c0d0,-1,1); }
  if(istep==0){ text(x,cy+40,"Instalar o Ferrix",0xffffff,-1,2); text(x,cy+96,"Copia o sistema para um disco",0xb0c0d0,-1,1); text(x,cy+116,"e cria a particao /home.",0xb0c0d0,-1,1); }
  else if(istep==1){ text(x,cy+30,"Escolha o disco",0xffffff,-1,2); int n=0;
    for(int k=0;k<4;k++)if(imib[k]){ fill(x,cy+80+k*36,330,28,k==idisk?acc:0x26313f); text(x+10,cy+86+k*36,"Disco",0xffffff,-1,1); text(x+58,cy+86+k*36,utoa(k,b),0xffffff,-1,1); text(x+90,cy+86+k*36,utoa(imib[k],b),0xffffff,-1,1); text(x+170,cy+86+k*36,"MiB",0xffffff,-1,1); n++; }
    if(!n)text(x,cy+90,"Nenhum disco disponivel.",0xff8080,-1,1); }
  else if(istep==2){ text(x,cy+30,"Particionar",0xffffff,-1,2); static const char*o[]={"Disco inteiro","Metade do disco","Um quarto do disco"}; static const int v[]={100,50,25};
    for(int k=0;k<3;k++){ fill(x,cy+80+k*36,330,28,v[k]==ipct?acc:0x26313f); text(x+10,cy+86+k*36,o[k],0xffffff,-1,1); } }
  else if(istep==3){ text(x,cy+30,"Resumo",0xffffff,-1,2); text(x,cy+90,"Disco:",0xb0c0d0,-1,1); text(x+64,cy+90,utoa(idisk,b),0xffffff,-1,1); text(x+90,cy+90,utoa(imib[idisk],b),0xffffff,-1,1); text(x+170,cy+90,"MiB",0xffffff,-1,1);
    text(x,cy+116,"/home usa (%):",0xb0c0d0,-1,1); text(x+128,cy+116,utoa(ipct,b),0xffffff,-1,1);
    text(x,cy+170,"TUDO neste disco sera apagado.",0xff8080,-1,1); }
  else if(istep==4){ text(x,cy+30,"Instalando...",0xffffff,-1,2); fill(x,cy+120,330,14,0x26313f); fill(x,cy+120,330*iprog/100,14,acc); text(x,cy+150,"Nao desligue.",0xb0c0d0,-1,1); }
  else if(iprog<0){ text(x,cy+60,"Falhou.",0xff8080,-1,2); text(x,cy+116,"Erro ao ler ou gravar o disco.",0xb0c0d0,-1,1); }
  else { text(x,cy+60,"Tudo pronto.",0xffffff,-1,2); text(x,cy+116,"O Ferrix foi instalado.",0xb0c0d0,-1,1); text(x,cy+136,"Desligue, tire o pendrive e ligue.",0xb0c0d0,-1,1); }
  if(istep!=4){ fill(cx+cw-126,cy+ch-42,110,28,acc); text(cx+cw-116,cy+ch-36,istep==3?"Instalar":istep==5?"Inicio":"Avancar",0xffffff,-1,1); }
  if(istep>0&&istep<4){ fill(cx+cw-246,cy+ch-42,110,28,0x26313f); text(cx+cw-236,cy+ch-36,"Voltar",0xffffff,-1,1); } }
static void iclick(int cx,int cy,int cw,int ch){
  if(istep!=4&&my>=cy+ch-42&&my<cy+ch-14){ if(mx>=cx+cw-126&&mx<cx+cw-16)inext(); else if(istep>0&&istep<4&&mx>=cx+cw-246&&mx<cx+cw-136)istep--; }
  else if(mx>=cx+166&&mx<cx+496&&my>=cy+80){ int k=(my-cy-80)/36; if(istep==1&&k<4&&imib[k])idisk=k; if(istep==2&&k<3)ipct=k==0?100:k==1?50:25; }
  damage(0,0,W,H); }
static int app_init(Win*w,int type){
  if(type==T_INST){ w->w=530+4;w->h=TH+340;scpy(w->title,"Instalador",24);iopen();return 0; }
  if(type==T_NOTES){ int t=slot(type,2); if(t<0)return -1; w->ti=t; w->w=520;w->h=TH+330; Note*N=&nt[t]; if(pend){scpy(N->path,pend,96);pend=0;} else {scpy(N->path,home_(),96);scat(N->path,"/notas.txt",96);} note_load(N); note_title(w); }
  else if(type==T_TASKS){ w->w=560; w->h=TH+380; scpy(w->title,"Gerenciador de Tarefas",24); tasks_refresh(0); }
  else if(type==T_APPEAR){ w->w=600; w->h=TH+456; scpy(w->title,"Ajustes",24); cfg_load(); }
  else if(type==T_CALC){ int t=slot(type,2); if(t<0)return -1; w->ti=t; w->w=240;w->h=TH+256; scpy(w->title,"Calculadora",24); Calc*c=&cl[t]; memset(c,0,sizeof*c); scpy(c->ent,"0",16); c->fresh=1; }
  else { int t=slot(type,3); if(t<0)return -1; w->ti=t; w->w=560;w->h=TH+340; scpy(w->title,"Arquivos",24); Fm*f=&fm[t]; memset(f,0,sizeof*f); scpy(f->path,home_(),96); fm_load(f); }
  return 0; }
static void app_key(int wi,int code){ Win*w=&ws[wi]; int ty=w->type;
  if(ty==T_NOTES){ Note*N=&nt[w->ti]; int cols=ncols(w),rows=nrows(w),R,C; nxy(N,cols,N->cur,&R,&C); int ch=kchar(code),j;
    if(ctrl){ if(ch=='s'||ch=='S'){note_save(N); S0(36);} }
    else if(code==28)note_ins(N,'\n'); else if(code==14)note_del(N,N->cur-1); else if(code==111)note_del(N,N->cur);
    else if(code==105){if(N->cur>0)N->cur--;} else if(code==106){if(N->cur<N->n)N->cur++;}
    else if(code==103||code==108||code==104||code==109){ int d=code==103?-1:code==108?1:code==104?-rows:rows; j=nmove(N,cols,R+d,C); if(j>=0)N->cur=j; }
    else if(code==102){j=nmove(N,cols,R,0);if(j>=0)N->cur=j;} else if(code==107){j=nmove(N,cols,R,9999);if(j>=0)N->cur=j;}
    else if(ch>=32&&ch<127)note_ins(N,ch);
    note_title(w); note_vis(w); damage(0,H-PH,W,PH); }
  else if(ty==T_CALC){ int ch=kchar(code),k=0; static const char kp[]="789-456+1230.";
    if(code>=71&&code<=83)k=kp[code-71]; else if(code==55)k='*'; else if(code==98)k='/'; else if(code==96||code==28)k='='; else if(code==14)k='<'; else if(code==1)k='C';
    else if(ch>='0'&&ch<='9')k=ch; else if(ch=='.'||ch==',')k='.'; else if(ch=='+'||ch=='-'||ch=='*'||ch=='/'||ch=='=')k=ch; else if(ch=='x'||ch=='X')k='*'; else if(ch=='c'||ch=='C')k='C';
    if(k)cpress(&cl[w->ti],k); }
  else { Fm*f=&fm[w->ti]; int rows=(w->h-TH-50)/20; if(rows<1)rows=1;
    if(code!=111)f->arm=-1;
    if(f->ren){ fm_ren_key(f,code); wdamage(wi); return; }
    if(code==60)fm_ren(f); else if(code==108&&f->sel<f->ne-1)f->sel++; else if(code==103&&f->sel>0)f->sel--;
    else if(code==109){f->sel+=rows; if(f->sel>=f->ne)f->sel=f->ne-1;} else if(code==104){f->sel-=rows; if(f->sel<0)f->sel=f->ne?0:-1;}
    else if(code==102)f->sel=f->ne?0:-1; else if(code==107)f->sel=f->ne-1;
    else if(code==28&&f->sel>=0)fm_open(f,f->sel); else if(code==14)fm_cd(f,".."); else if(code==111)fm_del(f); else if(code==63)fm_load(f); else if(ctrl&&kchar(code)=='n')fm_mkdir(f); else if(ctrl&&kchar(code)=='c')fm_clip(f,0); else if(ctrl&&kchar(code)=='x')fm_clip(f,1); else if(ctrl&&kchar(code)=='v')fm_paste(f);
    if(f->sel>=0){ if(f->sel<f->top)f->top=f->sel; if(f->sel>=f->top+rows)f->top=f->sel-rows+1; } }
  wdamage(wi); }
// ---- Ajustes (layout GNOME: barra lateral + grupos). Paginas (w->ti): 0 Aparencia, 1 Teclado, 2 Tela, 3 Rede, 4 Sistema, 5 Sobre. ----
static int ttop,tsel=-1,tselpid=-1; static void setwp(int n); static void apply_res(int nw,int nh); static void modes_load(void); static int nmodes,mdw[8],mdh[8];
#define NWP 4
static u32*wp_thumb(int n);
#define NPG 6
static const char*const cfg_pg[NPG]={"Aparencia","Teclado","Tela","Rede","Sistema","Sobre"};
static const char*const wpn[NWP+1]={"Padrao","Lago","Aurora","Crepusculo","Ondas"};
static int alen(const char*s){ int n=0; while(s[n])n++; return n; }
static void abtn(int x,int y,int w,int h,const char*t,int on){ fill(x,y,w,h,on?acc:0x39414d); box(x,y,w,h,0x7d8896); text(x+(w-8*alen(t))/2,y+(h-16)/2,t,0xffffff,-1,1); }
static const char*sfind(const char*h,const char*n){ for(;*h;h++){ int i=0; while(n[i]&&h[i]==n[i])i++; if(!n[i])return h; } return 0; }
static int fld(const char*b,const char*k,char*o,int max){ const char*p=sfind(b,k); if(!p)return 0; while(*p&&*p!=':')p++; if(!*p)return 0; p++; while(*p==' '||*p=='\t')p++;
  int i=0; while(*p&&*p!='\n'&&i<max-1)o[i++]=*p++; while(i>0&&o[i-1]==' ')i--; o[i]=0; return i>0; }
static int rdfile(const char*p,char*b,int n){ long fd=S2(5,p,0); if(fd<0){b[0]=0;return 0;} long r=S3(3,fd,b,n-1); S1(6,fd); if(r<0)r=0; b[r]=0; return (int)r; }
static char i_host[24],i_cpu[44],i_mem[20],i_kern[32],i_res[20],i_up[24],i_free[20],i_proc[8],i_ip[20],i_mask[20],i_gw[20],i_dns[20],i_mac[20],i_dhcp[16],i_wst[12],i_ssid[34]; static u32 hf_kb,ht_kb;
static u32 kbf(const char*b,const char*k){ char t[24]; u32 v=0; if(fld(b,k,t,24))for(int i=0;t[i]>='0'&&t[i]<='9';i++)v=v*10+(t[i]-'0'); return v; }
static void tok(const char*b,const char*k,char*o,int max,int sp){ const char*p=sfind(b,k); int i=0; if(p){ p+=alen(k); while(*p&&*p!='\n'&&(!sp||*p!=' ')&&i<max-1)o[i++]=*p++; } o[i]=0; if(!i)scpy(o,"-",max); }
static void cfg_load(void){ static char cb[2048],un[400]; char t[24]; int k;
  rdfile("/proc/cpuinfo",cb,sizeof cb); if(!fld(cb,"model name",i_cpu,44))scpy(i_cpu,"Desconhecido",44);
  rdfile("/proc/meminfo",cb,sizeof cb); u32 kb=0; if(fld(cb,"MemTotal",t,24)){ for(k=0;t[k]>='0'&&t[k]<='9';k++)kb=kb*10+(t[k]-'0'); }
  { u32 mib=kb/1024; char n[12]; if(mib>=1024){ u32 g=mib*10/1024; scpy(i_mem,utoa(g/10,n),20); scat(i_mem,".",20); scat(i_mem,utoa(g%10,n),20); scat(i_mem," GiB",20); }
    else { scpy(i_mem,utoa(mib,n),20); scat(i_mem," MiB",20); } }
  { char n[12]; u32 fk=hf_kb=kbf(cb,"HeapFree"); ht_kb=kbf(cb,"HeapTotal"); u32 fm=fk/1024; scpy(i_free,utoa(fm,n),20); scat(i_free," MiB",20);
    rdfile("/proc/uptime",cb,sizeof cb); u32 sec=0; for(k=0;cb[k]>='0'&&cb[k]<='9';k++)sec=sec*10+(cb[k]-'0'); i_up[0]=0;
    if(sec>=3600){ scpy(i_up,utoa(sec/3600,n),24); scat(i_up," h ",24); } scat(i_up,utoa(sec%3600/60,n),24); scat(i_up," min ",24); scat(i_up,utoa(sec%60,n),24); scat(i_up," s",24); }
  memset(un,0,sizeof un); S1(122,un); scpy(i_host,un+65,24); if(!i_host[0])scpy(i_host,"ferrix",24);
  scpy(i_kern,"Ferrix",32); rdfile("/proc/version",cb,sizeof cb); { const char*v=sfind(cb,"version "); if(v){ v+=8; scat(i_kern," ",32); int n=alen(i_kern); while(*v&&*v!=' '&&*v!='\n'&&n<31)i_kern[n++]=*v++; i_kern[n]=0; } }
  { char n[12]; scpy(i_res,utoa(W,n),20); scat(i_res," x ",20); scat(i_res,utoa(H,n),20); }
  rdfile("/proc/tasks",cb,sizeof cb); { int c=0; char n[12]; for(k=0;cb[k];k++)if(cb[k]=='\n')c++; scpy(i_proc,utoa(c>0?c-1:0,n),8); }
  rdfile("/proc/net",cb,sizeof cb); if(sfind(cb,"mac ")){ tok(cb,"mac ",i_mac,20,1); tok(cb,"ip ",i_ip,20,1); tok(cb,"mascara ",i_mask,20,1); tok(cb,"gw ",i_gw,20,1); tok(cb,"dns ",i_dns,20,1); tok(cb,"dhcp ",i_dhcp,16,1); } else { scpy(i_mac,"-",20); scpy(i_ip,"Sem rede",20); scpy(i_mask,"-",20); scpy(i_gw,"-",20); scpy(i_dns,"-",20); scpy(i_dhcp,"-",16); }
  rdfile("/proc/wifi",cb,sizeof cb); if(sfind(cb,"state ")){ tok(cb,"state ",i_wst,12,1); tok(cb,"ssid ",i_ssid,34,0); } else { scpy(i_wst,"nodev",12); scpy(i_ssid,"-",34); } }
#define PX (cx+166)
#define PW (cw-182)
#define Y_THEME (cy+48)
#define Y_ACC (Y_THEME+40+28)
#define Y_WP (Y_THEME+162+14+22)
#define RH 34
static void grp(int x,int y,int w,int n){ fill(x,y,w,n*RH,0x363b44); for(int i=1;i<n;i++)fill(x+8,y+i*RH,w-16,1,0x2b2f36); }
static void crow(int x,int y,int w,int i,const char*k,const char*v){ y+=i*RH; text(x+12,y+9,k,0xe6e6e6,-1,1); text(x+w-12-8*alen(v),y+9,v,0x9aa3ad,-1,1); }
static void dappear(Win*w,int cx,int cy,int cw,int ch){ int pg=w->ti; if(pg<0||pg>=NPG)pg=0;
  fill(cx,cy,150,ch,0x23272e); fill(cx+150,cy,cw-150,ch,0x2b2f36); fill(cx+150,cy+32,cw-150,1,0x3a4049);
  for(int i=0;i<NPG;i++){ int y=cy+8+i*RH; if(i==pg)fill(cx+6,y,138,30,acc); text(cx+18,y+7,cfg_pg[i],0xffffff,-1,1); }
  text(cx+150+(cw-150-8*alen(cfg_pg[pg]))/2,cy+8,cfg_pg[pg],0xffffff,-1,1);
  int bx=PX+PW-12-150;
  if(pg==0){ grp(PX,Y_THEME,PW,1); fill(PX,Y_THEME,PW,40,0x363b44); fill(PX,Y_THEME+40,PW,122,0x363b44); fill(PX+8,Y_THEME+40,PW-16,1,0x2b2f36);
    text(PX+12,Y_THEME+12,"Tema",0xe6e6e6,-1,1); abtn(bx,Y_THEME+8,70,24,"Claro",light); abtn(bx+80,Y_THEME+8,70,24,"Escuro",!light);
    text(PX+12,Y_THEME+40+8,"Cor de destaque",0xe6e6e6,-1,1);
    for(int i=0;i<NACC;i++){ int x=PX+12+(i%6)*65,y=Y_ACC+(i/6)*28; if(acc==accs[i])rfill(x-2,y-2,60,26,0xffffff); rfill(x,y,56,22,accs[i]); }
    text(PX,Y_WP-20,"Fundo de tela",0xb0b8c2,-1,1); fill(PX,Y_WP,PW,170,0x363b44);
    for(int i=0;i<=NWP&&i<6;i++){ int x=PX+12+(i%3)*128,y=Y_WP+8+(i/3)*80;
      if(!i){ rfill(x,y,112,31,0x1a2a44); rfill(x,y+31,112,31,0x2a4468); } else { u32*th_=wp_thumb(i); if(th_)for(int yy=0;yy<62;yy++)for(int xx=0;xx<112;xx++)rfill(x+xx,y+yy,1,1,th_[yy*112+xx]); }
      if(wp==i){ rfill(x-2,y-2,116,2,0xffffff); rfill(x-2,y+62,116,2,0xffffff); rfill(x-2,y-2,2,66,0xffffff); rfill(x+112,y-2,2,66,0xffffff); }
      text(x,y+64,wpn[i],0xd0d0d0,-1,1); } }
  else if(pg==1){ grp(PX,Y_THEME,PW,1); text(PX+12,Y_THEME+12,"Layout do teclado",0xe6e6e6,-1,1); abtn(bx,Y_THEME+8,70,24,"ABNT2",abnt2); abtn(bx+80,Y_THEME+8,70,24,"US",!abnt2); }
  else if(pg==2){ int y1=Y_THEME-8; grp(PX,y1,PW,1); crow(PX,y1,PW,0,"Resolucao atual",i_res);
    text(PX,y1+RH+14,"Resolucoes disponiveis",0xb0b8c2,-1,1); int y2=y1+RH+36; fill(PX,y2,PW,(nmodes?nmodes:1)*RH,0x363b44);
    if(!nmodes)text(PX+12,y2+9,"Nenhuma outra resolucao disponivel",0x9aa3ad,-1,1);
    for(int i=0;i<nmodes;i++){ char t[24],n[12]; scpy(t,utoa(mdw[i],n),24); scat(t," x ",24); scat(t,utoa(mdh[i],n),24); int cu=(mdw[i]==W&&mdh[i]==H);
      if(i)fill(PX+8,y2+i*RH,PW-16,1,0x2b2f36); text(PX+12,y2+i*RH+9,t,0xe6e6e6,-1,1); abtn(PX+PW-12-90,y2+i*RH+5,90,24,cu?"Atual":"Aplicar",cu); } }
  else if(pg==3){ grp(PX,Y_THEME-8,PW,2); crow(PX,Y_THEME-8,PW,0,"Wi-Fi",i_wst); crow(PX,Y_THEME-8,PW,1,"Rede sem fio",i_ssid);
    int y2=Y_THEME-8+2*RH+14; grp(PX,y2,PW,6); crow(PX,y2,PW,0,"Endereco IP",i_ip); crow(PX,y2,PW,1,"Mascara",i_mask); crow(PX,y2,PW,2,"Gateway",i_gw); crow(PX,y2,PW,3,"DNS",i_dns); crow(PX,y2,PW,4,"MAC (eth0)",i_mac); crow(PX,y2,PW,5,"DHCP",i_dhcp); }
  else if(pg==4){ int y1=Y_THEME-8; grp(PX,y1,PW,5); crow(PX,y1,PW,0,"Memoria total",i_mem); crow(PX,y1,PW,1,"Memoria livre",i_free); crow(PX,y1,PW,2,"Processos",i_proc); crow(PX,y1,PW,3,"Tempo ligado",i_up); crow(PX,y1,PW,4,"Processador",i_cpu);
    int y2=y1+5*RH+14; fill(PX,y2,PW,56,0x363b44); text(PX+12,y2+8,"Uso da memoria do sistema",0xe6e6e6,-1,1); int bw=PW-24; fill(PX+12,y2+32,bw,12,0x23272e);
    u32 us=ht_kb>hf_kb?ht_kb-hf_kb:0; int fw=ht_kb>63?(int)((us>>6)*bw/(ht_kb>>6)):0; if(fw>bw)fw=bw; if(fw>0)fill(PX+12,y2+32,fw,12,acc); }
  else { int px=cx+150+(cw-150-6*32)/2; text(px,cy+44,"Ferrix",acc,-1,4);
    int y1=cy+128; grp(PX,y1,PW,4); crow(PX,y1,PW,0,"Nome do dispositivo",i_host); crow(PX,y1,PW,1,"Memoria",i_mem); crow(PX,y1,PW,2,"Processador",i_cpu); crow(PX,y1,PW,3,"Tela",i_res);
    int y2=y1+4*RH+14; grp(PX,y2,PW,4); crow(PX,y2,PW,0,"Nome do SO","Ferrix"); crow(PX,y2,PW,1,"Tipo do SO","32 bits (i686)"); crow(PX,y2,PW,2,"Kernel",i_kern); crow(PX,y2,PW,3,"Sistema de janelas","rx"); } }
#define IN(x,y,ww,hh) (mx>=(x)&&mx<(x)+(ww)&&my>=(y)&&my<(y)+(hh))
static void appear_click(int wi,int cx,int cy,int cw,int ch){ Win*w=&ws[wi]; (void)ch;
  for(int i=0;i<NPG;i++)if(IN(cx+6,cy+8+i*RH,138,30)){ w->ti=i; cfg_load(); if(i==2)modes_load(); wdamage(wi); return; }
  int bx=PX+PW-12-150;
  if(w->ti==0){ if(IN(bx,Y_THEME+8,70,24)&&!light){light=1;damage(0,0,W,H);} else if(IN(bx+80,Y_THEME+8,70,24)&&light){light=0;damage(0,0,W,H);}
    for(int i=0;i<NACC;i++)if(IN(PX+12+(i%6)*65,Y_ACC+(i/6)*28,56,22)){acc=accs[i];damage(0,0,W,H);}
    for(int i=0;i<=NWP&&i<6;i++)if(IN(PX+12+(i%3)*128,Y_WP+8+(i/3)*80,112,62)){ setwp(i); damage(0,0,W,H); } }
  else if(w->ti==1){ if(IN(bx,Y_THEME+8,70,24))abnt2=1; else if(IN(bx+80,Y_THEME+8,70,24))abnt2=0; wdamage(wi); }
  else if(w->ti==2){ int y2=Y_THEME-8+RH+36; for(int i=0;i<nmodes;i++)if(IN(PX+PW-12-90,y2+i*RH+5,90,24)){ apply_res(mdw[i],mdh[i]); return; } } }
// ---- Gerenciador de Tarefas: Aplicativos (janelas do rx), Processos (/proc/tasks), Desempenho (historico) e Rede ----
typedef struct{int pid,ppid,uid;char st;char name[20];}Pr;
static Pr pr[64]; static int npr,nthr; static u8 mh[60],ph[60]; static char tmsg[40];
static int pint(const char**p){ while(**p==' ')(*p)++; int v=0; while(**p>='0'&&**p<='9'){ if(v<100000000)v=v*10+(**p-'0'); (*p)++; } return v; }
static void tasks_refresh(int tab){ static char tb[6144]; rdfile("/proc/tasks",tb,sizeof tb); npr=nthr=0; const char*p=tb; while(*p&&*p!='\n')p++;
  while(*p=='\n'){ p++; if(!*p)break; int tid=pint(&p),tg=pint(&p),pp=pint(&p),ui=pint(&p); pint(&p); while(*p==' ')p++; char st=*p; while(*p&&*p!=' ')p++; while(*p==' ')p++;
    char nm[20]; int n=0; while(*p&&*p!=' '&&*p!='\n'&&n<19)nm[n++]=*p++; nm[n]=0; while(*p&&*p!='\n')p++;
    nthr++; if(tid==tg&&npr<64){ Pr*q=&pr[npr++]; q->pid=tg;q->ppid=pp;q->uid=ui;q->st=st;scpy(q->name,nm,20); } }
  rdfile("/proc/meminfo",tb,sizeof tb); u32 ht=kbf(tb,"HeapTotal"),hf=kbf(tb,"HeapFree"); int pc=(ht>63&&ht>hf)?(int)(((ht-hf)>>6)*100/(ht>>6)):0; if(pc>100)pc=100;
  memmove(mh,mh+1,59); mh[59]=pc; memmove(ph,ph+1,59); ph[59]=npr>100?100:npr; if(tab>=2)cfg_load(); }
static const char*const tab_n[4]={"Aplicativos","Processos","Desempenho","Rede"};
static int wlist(int*ix){ int n=0; for(int i=0;i<MAXW;i++)if(ws[i].used)ix[n++]=i; return n; }
static void tcol(int x,int y,const char*s,int maxc,u32 c){ char t[40]; if(maxc<1)return; scpy(t,s,maxc+1<40?maxc+1:40); text(x,y,t,c,-1,1); }
static void graph(int x,int y,int w,int h,const u8*d){ fill(x,y,w,h,0x23272e); for(int g=1;g<4;g++)fill(x,y+h*g/4,w,1,0x2f343c); int bw=(w-8)/60; if(bw<1)bw=1;
  for(int i=0;i<60;i++){ int hh=d[i]*(h-8)/100; if(hh>0)fill(x+4+i*(w-8)/60,y+h-4-hh,bw,hh,acc); } box(x,y,w,h,0x4a515c); }
static void dtasks(Win*w,int cx,int cy,int cw,int ch){ int tab=w->ti; if(tab<0||tab>3)tab=0; char a[16],b[16]; int ix[MAXW],nw=wlist(ix);
  fill(cx,cy,cw,ch,0x2b2f36);
  for(int i=0;i<4;i++){ int x=cx+8+i*100; fill(x,cy+6,96,24,i==tab?0x363b44:0x23272e); if(i==tab)fill(x,cy+28,96,2,acc); text(x+(96-8*alen(tab_n[i]))/2,cy+11,tab_n[i],i==tab?0xffffff:0x9aa3ad,-1,1); }
  int ly=cy+36,lh=ch-36-60,by=cy+ch-52,vis=(lh-20)/20,bx=cx+cw-8;
  if(tab<2){ fill(cx+8,ly,cw-16,lh,0x363b44); fill(cx+8,ly,cw-16,20,0x23272e);
    if(tab==0){ text(cx+16,ly+2,"Tarefa",0xb0b8c2,-1,1); text(cx+cw-140,ly+2,"Status",0xb0b8c2,-1,1);
      for(int r=0;r<vis;r++){ int k=ttop+r; if(k>=nw)break; int y=ly+20+r*20; Win*q=&ws[ix[k]]; if(k==tsel)fill(cx+8,y,cw-16,20,acc); icon(cx+14,y+2,wicon(q->type)); tcol(cx+34,y+2,q->title,(cw-200)/8,0xe6e6e6);
        text(cx+cw-140,y+2,q->min?"Minimizada":(ix[k]==focus?"Em foco":"Executando"),k==tsel?0xffffff:0x9aa3ad,-1,1); }
      abtn(bx-110,by,110,26,"Nova tarefa",0); abtn(bx-242,by,124,26,"Alternar para",0); abtn(bx-390,by,140,26,"Finalizar tarefa",0); }
    else { text(cx+16,ly+2,"Nome",0xb0b8c2,-1,1); text(cx+cw-330,ly+2,"PID",0xb0b8c2,-1,1); text(cx+cw-270,ly+2,"Usuario",0xb0b8c2,-1,1); text(cx+cw-190,ly+2,"PPID",0xb0b8c2,-1,1); text(cx+cw-120,ly+2,"Estado",0xb0b8c2,-1,1);
      for(int r=0;r<vis;r++){ int k=ttop+r; if(k>=npr)break; int y=ly+20+r*20; Pr*q=&pr[k]; u32 c=pr[k].pid==tselpid?0xffffff:0xe6e6e6; if(q->pid==tselpid)fill(cx+8,y,cw-16,20,acc);
        tcol(cx+16,y+2,q->name,(cw-360)/8,c); text(cx+cw-330,y+2,utoa(q->pid,a),c,-1,1); text(cx+cw-270,y+2,q->uid?utoa(q->uid,b):"root",c,-1,1); text(cx+cw-190,y+2,(q->ppid>0&&q->ppid<100000)?utoa(q->ppid,a):"-",c,-1,1);
        text(cx+cw-120,y+2,q->st=='Z'?"Encerrado":q->st=='S'?"Aguardando":"Executando",c,-1,1); }
      abtn(bx-160,by,160,26,"Finalizar processo",0); } }
  else if(tab==2){ int bw=(cw-32)/2; char t[40]; scpy(t,"Uso de memoria  ",40); scat(t,utoa(mh[59],a),40); scat(t,"%",40); text(cx+8,cy+38,t,0xe6e6e6,-1,1); text(cx+24+bw,cy+38,"Processos",0xe6e6e6,-1,1);
    graph(cx+8,cy+56,bw,100,mh); graph(cx+24+bw,cy+56,bw,100,ph); int y=cy+170; grp(cx+8,y,cw-16,4);
    crow(cx+8,y,cw-16,0,"Processos",utoa(npr,a)); crow(cx+8,y,cw-16,1,"Tarefas (threads)",utoa(nthr,a)); crow(cx+8,y,cw-16,2,"Janelas abertas",utoa(nw,a)); crow(cx+8,y,cw-16,3,"Tempo ligado",i_up); }
  else { grp(cx+8,cy+40,cw-16,8); int y=cy+40,x=cx+8,ww=cw-16; crow(x,y,ww,0,"Wi-Fi",i_wst); crow(x,y,ww,1,"Rede sem fio",i_ssid); crow(x,y,ww,2,"Endereco IP",i_ip); crow(x,y,ww,3,"Mascara",i_mask);
    crow(x,y,ww,4,"Gateway",i_gw); crow(x,y,ww,5,"DNS",i_dns); crow(x,y,ww,6,"MAC (eth0)",i_mac); crow(x,y,ww,7,"DHCP",i_dhcp); }
  fill(cx,cy+ch-22,cw,22,0x23272e); char s[60]; scpy(s,"Processos: ",60); scat(s,utoa(npr,a),60); scat(s,"   Janelas: ",60); scat(s,utoa(nw,a),60); scat(s,"   Memoria: ",60); scat(s,utoa(mh[59],a),60); scat(s,"%",60);
  text(cx+10,cy+ch-19,s,0x9aa3ad,-1,1); if(tmsg[0])text(cx+cw-10-8*alen(tmsg),cy+ch-19,tmsg,0xffd27f,-1,1); }
static void tasks_click(int wi,int cx,int cy,int cw,int ch){ Win*w=&ws[wi]; int tab=w->ti,ix[MAXW],nw=wlist(ix);
  for(int i=0;i<4;i++)if(IN(cx+8+i*100,cy+6,96,24)){ w->ti=i; tsel=-1; tselpid=-1; ttop=0; tmsg[0]=0; tasks_refresh(i); wdamage(wi); return; }
  int ly=cy+36,lh=ch-36-60,by=cy+ch-52,bx=cx+cw-8; tmsg[0]=0;
  if(tab<2&&IN(cx+8,ly+20,cw-16,lh-20)){ int k=ttop+(my-ly-20)/20; if(tab==0){ if(k<nw)tsel=k; } else if(k<npr)tselpid=pr[k].pid; }
  if(tab==0){ if(IN(bx-110,by,110,26)){ add_win(T_TERM); damage(0,H-PH,W,PH); }
    else if(IN(bx-242,by,124,26)&&tsel>=0&&tsel<nw){ int j=ix[tsel]; ws[j].min=0; set_focus(j); wdamage(j); damage(0,H-PH,W,PH); }
    else if(IN(bx-390,by,140,26)&&tsel>=0&&tsel<nw){ int j=ix[tsel]; close_win(j); tsel=-1; damage(0,H-PH,W,PH); } }
  else if(tab==1&&IN(bx-160,by,160,26)){ if(tselpid<=1||tselpid==(int)S0(20))scpy(tmsg,"Processo protegido",40); else if(S2(37,tselpid,9)<0)scpy(tmsg,"Nao foi possivel finalizar",40); else scpy(tmsg,"Processo finalizado",40); tselpid=-1; tasks_refresh(1); }
  wdamage(wi); }
static void app_click(int wi){ Win*w=&ws[wi]; int cx=w->x+2,cy=w->y+TH,cw=w->w-4,ch=w->h-TH-2,ty=w->type;
  if(ty==T_INST){ iclick(cx,cy,cw,ch); return; }
  if(ty==T_APPEAR){ appear_click(wi,cx,cy,cw,ch); return; } if(ty==T_TASKS){ tasks_click(wi,cx,cy,cw,ch); return; }
  if(ty==T_NOTES){ Note*N=&nt[w->ti]; if(my<cy+24){ int b=mx<cx+4?-1:(mx-cx-4)/28; if(b==0){N->n=N->cur=N->top=N->dirty=0;} else if(b==1)add_win(T_FILES); else if(b==2){note_save(N); S0(36);} note_title(w); damage(0,H-PH,W,PH); }
    else if(my<cy+ch-18){ int R=N->top+(my-cy-26)/16,C=(mx-cx)/8-0; int j=nmove(N,ncols(w),R<0?0:R,C<0?0:C); N->cur=j>=0?j:N->n; } }
  else if(ty==T_CALC){ for(unsigned i=0;i<sizeof cb/sizeof*cb;i++){ int bx=cx+6+cb[i].c*58,by=cy+50+cb[i].r*38,bw=54+(cb[i].s-1)*58; if(mx>=bx&&mx<bx+bw&&my>=by&&my<by+34){cpress(&cl[w->ti],cb[i].k);break;} } }
  else if(ty==T_FILES){ Fm*f=&fm[w->ti]; if(f->ren){f->ren=0;f->st[0]=0;}
    if(my<cy+28){ int b=mx<cx+4?-1:(mx-cx-4)/28; if(b==0){char t[96];scpy(t,f->prev,96);if(t[0])fm_go(f,t);} else if(b==1)fm_cd(f,".."); else if(b==2)fm_go(f,home_()); else if(b==3)fm_mkdir(f); else if(b==4)fm_del(f); }
    else if(mx<cx+120){ int i=(my-cy-30)/24; if(i>=0&&i<3)fm_go(f,i==0?home_():i==1?"/":"/tmp"); }
    else if(my<cy+ch-18&&my>=cy+30){ int k=f->top+(my-cy-30)/20; if(k<f->ne){ long t=ms(); if(k==f->sel&&t-f->last<500){f->last=0;fm_open(f,k);} else {f->sel=k;f->last=t;f->st[0]=0;} } } }
  wdamage(wi); }
static void wheel(int v){ if(focus<0)return; Win*w=&ws[focus]; if(w->type==T_FILES){ Fm*f=&fm[w->ti]; f->top-=v*3; if(f->top>f->ne-1)f->top=f->ne-1; if(f->top<0)f->top=0; }
  else if(w->type==T_NOTES){ Note*N=&nt[w->ti]; N->top-=v*3; if(N->top<0)N->top=0; } else if(w->type==T_TASKS){ ttop-=v*3; if(ttop<0)ttop=0; } else return; wdamage(focus); }

// ---------- desenho ----------
static void draw_win(int i){ Win*w=&ws[i]; int f=(i==focus); int x=w->x,y=w->y;
  fill(x,y,w->w,w->h,f?0x2f4468:0x50555c); fill(x+1,y+1,w->w-2,TH-1,f?acc:0x6b727b);
  char t[24];scpy(t,w->title,((w->w-90)/8)<24?(w->w-90)/8:24); icon(x+4,y+2,wicon(w->type)); text(x+24,y+2,t,0xffffff,-1,1);
  const char*gl="_+x"; for(int k=0;k<3;k++){int bx=x+w->w-20*(3-k)-1; fill(bx,y+3,17,15,k==2?0xa84a4a:0x7d8896); gch(bx+4,y+2,gl[k],0xffffff,-1,1);}
  int cx=x+2,cy=y+TH,cw=w->w-4,ch=w->h-TH-2;
  if(w->type==T_GBA){ if(cw>0&&ch>0) for(int py=cy>cy0?cy:cy0;py<cy+ch&&py<cy1;py++){ const u32*src=gbuf+(py-cy)*160/ch*240; for(int px=cx>cx0?cx:cx0;px<cx+cw&&px<cx1;px++)scn[py*W+px]=src[(px-cx)*240/cw]; } }
  else if(w->type==T_TERM){ Term*tt=&tm[w->ti]; fill(cx,cy,cw,ch,light?0xf4f4f0:0x101418); u32 pc=light?acc:((acc>>1)&0x7f7f7f)+0x7f7f7f; int rows=(ch-4)/16,cols=(cw-8)/8; if(cols>TC-1)cols=TC-1; if(rows<1)rows=1;
    int s=tt->n-rows;if(s<0)s=0; for(int r=0;s+r<tt->n&&r<rows;r++){ char ln[TC+1];memcpy(ln,tt->l[s+r],TC);ln[cols]=0; unsigned pl=tt->pl[s+r]; if(pl&&pl<=(unsigned)cols){ unsigned c=0; while(c<pl&&ln[c]!=':')c++;
      for(int k=0;ln[k];k++){u32 col=(unsigned)k<c?0x55ff55:(unsigned)k==c?0xffffff:(unsigned)k<pl-2?pc:0xffffff; gch(cx+4+k*8,cy+2+r*16,(u8)ln[k],col,-1,1);} }
    else for(int k=0;ln[k];k++){ int q=tt->co[s+r][k]; u32 col=q?pal256(q-1):0xd0d0d0; if(light&&q)col=(col>>1)&0x7f7f7f; gch(cx+4+k*8,cy+2+r*16,(u8)ln[k],col,-1,1); } }
    if(f&&bl){int r=tt->n-1-s; if(r<rows)fill(cx+4+tt->cx*8,cy+2+r*16+13,8,2,pc);} }
  else if(w->type==T_CLOCK){ fill(cx,cy,cw,ch,0x14202e); char b[12];clockstr(b,1); int tw=8*8*3; text(cx+(cw-tw)/2,cy+(ch-48)/2,b,0x7fd0ff,-1,3); }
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
static void wf_icon(int x,int y){ int up=seq(wf_st,"up"),busy=seq(wf_st,"scan")||seq(wf_st,"conn"),nb=up?wf_bars():busy?4:0;
  u32 on=up?0x7fd0ff:0xe0a030,off=0x59616e; for(int i=0;i<4;i++)fill(x+3+i*5,y+PH-9-(i*3+3)+3,3,i*3+3,i<nb?on:off); }
static void draw_panel(void){ int y=H-PH; fill(0,y,W,PH,0x262a31); fill(0,y,W,1,0x4a5160);
  fill(3,y+3,62,PH-6,menu_open?acc:0x39414d); icon(7,y+6,IC_SYS); text(26,y+6,"Menu",0xffffff,-1,1);
  fill(66,y+4,1,PH-8,0x4a5160); fill(158,y+4,1,PH-8,0x4a5160); { static const u8 li[4]={IC_TERM,IC_FILES,IC_NOTES,IC_CALC}; for(int k=0;k<4;k++)icon(70+k*22,y+6,li[k]); }
  int x=164;
  for(int i=0;i<MAXW;i++)if(ws[i].used){ int f=(i==focus&&!ws[i].min); fill(x,y+3,120,PH-6,f?acc:0x39414d); char t[16];scpy(t,ws[i].title,13); icon(x+4,y+6,wicon(ws[i].type)); text(x+24,y+6,t,ws[i].min?0x909090:0xffffff,-1,1);  x+=124; }
  char b[12];clockstr(b,1); text(W-8*8-10,y+6,b,0xffffff,-1,1); wf_icon(W-104,y); }
static void draw_menu(void){ for(int L=0;L<menu_open;L++){ Mn*m=&mn[L]; fill(m->x,m->y,m->w,m->h,0x2b313a); box(m->x,m->y,m->w,m->h,0x7d8896); int y=m->y+2,k=0;
  for(const MI*i=m->it;i->t;i++,k++){ int h=mih(i); if(SEP(i))fill(m->x+4,y+3,m->w-8,1,0x4a5160);
    else { if(k==m->sel)fill(m->x+2,y,m->w-4,h,acc); icon(m->x+6,y+3,i->ic); text(m->x+28,y+3,i->t,0xffffff,-1,1); if(i->sub)text(m->x+m->w-16,y+3,">",0xffffff,-1,1); } y+=h; } } }
static const char*cur[]={"X          ","XX         ","X.X        ","X..X       ","X...X      ","X....X     ","X.....X    ","X......X   ","X.......X  ","X........X ","X.....XXXXX","X..X..X    ","X.X X..X   ","XX  X..X   ","X    X..X  ","     XX    "};
#define DIX(k) (dpx[k]-16)
#define DIY(k) (dpy[k])
static void ddmg(int k){ damage(DIX(k)-2,DIY(k)-2,68,58); }
static void snap(int k){ int mg=(W-48-64)/80,ng=(H-PH-52-24)/88,gx=(dpx[k]-64+40)/80,gy=(dpy[k]-24+44)/88,bx=0,by=0,bd=1<<30; if(mg<0)mg=0; if(ng<0)ng=0; if(gx>mg)gx=mg; if(gy>ng)gy=ng;
  for(int y=0;y<=ng;y++)for(int x=0;x<=mg;x++){ int u=0; for(int j=0;j<3;j++)if(j!=k&&(dpx[j]-64)/80==x&&(dpy[j]-24)/88==y)u=1; if(u)continue; int d=(x-gx)*(x-gx)+(y-gy)*(y-gy); if(d<bd){bd=d;bx=x;by=y;} }
  ddmg(k); dpx[k]=64+bx*80; dpy[k]=24+by*88; ddmg(k); }
static int ox=-100,oy=-100,vfd=-1;
static void blit(int x0,int y0,int x1,int y1){ int hx=cuhot[ccur][0],hy=cuhot[ccur][1],bx=mx-hx; const unsigned*cd=cudat[ccur];
  for(int y=y0;y<y1;y++){ u32*d=fb+y*(PITCH/4)+x0,*s=scn+y*W+x0; unsigned n=x1-x0; u32 save[CS]; int r=y-(my-hy),in=r>=0&&r<CS;
    if(in)for(int c=0;c<CS;c++){int x=bx+c;if(x>=x0&&x<x1){ save[c]=scn[y*W+x]; u32 p=cd[r*CS+c]; u32 a=p>>24; if(a){ u32 g=save[c],o=0; for(int sh=0;sh<24;sh+=8){ u32 f=(p>>sh)&255,b=(g>>sh)&255; o|=((f*(a+1)+b*(255-a))>>8)<<sh; } scn[y*W+x]=o; } } }
    __asm__ volatile("rep movsl":"+D"(d),"+S"(s),"+c"(n)::"memory");
    if(in)for(int c=0;c<CS;c++){int x=bx+c;if(x>=x0&&x<x1)scn[y*W+x]=save[c];} } }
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
  if(ilive){ icon32(W-70,20,IC_SYS); text(W-94,56,"Instalador",0xffffff,-1,1); }
  for(int k=0;k<nz;k++){int i=zo[k]; if(!ws[i].min)draw_win(i);} draw_panel(); if(menu_open)draw_menu();
  S3(54,vfd,0x40044620,0); // FBIO_WAITFORVSYNC
  blit(dx0,dy0,dx1,dy1); dx1=dx0=0; }
// ---------- entrada ----------
static int pick(int x,int y){ for(int k=nz-1;k>=0;k--){int i=zo[k];Win*w=&ws[i];if(!w->min&&x>=w->x&&x<w->x+w->w&&y>=w->y&&y<w->y+w->h)return i;} return -1; }
static void toggle_max(int i){ Win*w=&ws[i]; wdamage(i); if(!w->max){w->sx=w->x;w->sy=w->y;w->sw=w->w;w->sh=w->h;w->x=0;w->y=0;w->w=W;w->h=H-PH;w->max=1;} else {w->x=w->sx;w->y=w->sy;w->w=w->sw;w->h=w->sh;w->max=0;} wdamage(i); }
static void mgeom(Mn*m){ int h=4,w=130; for(const MI*i=m->it;i->t;i++){h+=mih(i);int l=slen(i->t)*8+56;if(l>w)w=l;} m->w=w;m->h=h; }
static void mdmg(void){ for(int L=0;L<menu_open;L++)damage(mn[L].x,mn[L].y,mn[L].w+1,mn[L].h+1); damage(0,H-PH,70,PH); }
static void menu_close(void){ mdmg(); menu_open=0; }
static int mhit(Mn*m,int px,int py){ if(px<m->x||px>=m->x+m->w||py<m->y||py>=m->y+m->h)return -2; int y=m->y+2,k=0; for(const MI*i=m->it;i->t;i++,k++){int h=mih(i);if(py<y+h)return k;y+=h;} return -1; }
static void open_menu_w(const MI*it,int x,int y){ Mn*m=&mn[0]; m->it=it; m->sel=-1; mgeom(m); if(y<0)y=H-PH-m->h; if(x+m->w>W)x=W-m->w; if(y+m->h>H-PH)y=H-PH-m->h; if(y<0)y=0; m->x=x;m->y=y; menu_open=1; mdmg(); }
static void open_menu(int x,int y){ open_menu_w(m_root,x,y); }
static void open_sub(int k){ Mn*p=&mn[0],*m=&mn[1]; int y=p->y; for(int i=0;i<k;i++)y+=mih(p->it+i); m->it=(const MI*)p->it[k].sub; m->sel=-1; mgeom(m);
  m->x=p->x+p->w-3; if(m->x+m->w>W)m->x=p->x-m->w+3; m->y=y; if(m->y+m->h>H-PH)m->y=H-PH-m->h; menu_open=2; mdmg(); }
static char*wsa(char*d,const char*s){ while(*s)*d++=*s++; *d=0; return d; }
static char wf_tx[12][44]; static MI m_wifi[12];
static void wf_cmd(const char*s){ long fd=S3(5,"/proc/wifi",1,0); if(fd<0)return; int n=0; while(s[n])n++; S3(4,fd,s,n); S1(6,fd); }
static void wifi_menu(void){ int k=0; wf_read();
  char*d=wf_tx[k]; if(seq(wf_st,"nodev"))wsa(d,"Wi-Fi: sem adaptador"); else if(seq(wf_st,"up")){d=wsa(d,"Conectado: ");scpy(d,wf_ssid,22);} else if(seq(wf_st,"scan"))wsa(d,"Buscando redes..."); else if(seq(wf_st,"conn"))wsa(d,"Conectando..."); else wsa(d,"Desconectado");
  m_wifi[k]=(MI){wf_tx[k],IC_SYS,0,0}; k++; m_wifi[k]=(MI){"-",0,0,0}; k++;
  if(!wf_n&&!seq(wf_st,"nodev")){ wsa(wf_tx[k],"(nenhuma rede)"); m_wifi[k]=(MI){wf_tx[k],IC_SYS,0,0}; k++; }
  for(int i=0;i<wf_n&&k<9;i++){ char*e=wf_tx[k]; if(seq(wf_ssid,wf_ap[i].s)&&seq(wf_st,"up"))e=wsa(e,"> "); scpy(e,wf_ap[i].s,22); while(*e)e++; *e++=' '; *e++='0'+wf_ap[i].b; e=wsa(e,"/4"); if(wf_ap[i].sec)wsa(e," *"); m_wifi[k]=(MI){wf_tx[k],IC_SYS,210+i,0}; k++; }
  if(!seq(wf_st,"nodev")){ m_wifi[k]=(MI){"-",0,0,0}; k++; m_wifi[k]=(MI){"Buscar redes",IC_SYS,200,0}; k++; if(seq(wf_st,"up")){ m_wifi[k]=(MI){"Desconectar",IC_BACK,201,0}; k++; } }
  m_wifi[k]=(MI){0,0,0,0}; open_menu_w(m_wifi,W-170,-1); }
static void wifi_act(int a){ if(a==200)wf_cmd("scan\n"); else if(a==201)wf_cmd("disconnect\n"); else if(a>=210&&a-210<wf_n){ char c[96],*e=wsa(c,"connect\t"); e=wsa(e,wf_ap[a-210].s); wsa(e,"\t\n"); wf_cmd(c); } wf_read(); }
static void menu_act(int a){ if(a==A_GBA||a==A_GBA2){ const char*r=a==A_GBA?"/home/live/sonic1.gba":"/home/live/sonic.gba";
    if(gpid>0&&r!=grom){ int st; for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_GBA)close_win(i); gba_stop(); S3(114,gpid,&st,0); gpid=0; S1(6,gfd); S1(6,gkfd); gfd=gkfd=-1; }
    grom=r; add_win(T_GBA); damage(0,H-PH,W,PH); return; } if(a>=150&&a<160){fm_menu(a);damage(0,0,W,H);return;} if(a>=200){wifi_act(a);damage(0,H-PH,W,PH);return;} if(a==A_TASKS)add_win(T_TASKS); else if(a==A_TERM)add_win(T_TERM); else if(a==A_CLOCK)add_win(T_CLOCK); else if(a==A_ABOUT||a==A_KBD){ int k=add_win(T_APPEAR); if(k>=0)ws[k].ti=a==A_ABOUT?5:1; } else if(a==A_THEME){light=!light;damage(0,0,W,H);} else if(a>=A_WP0&&a<A_WP0+5)setwp(a-A_WP0); else if(a==A_QUIT)quit_req=1; else if(a==A_APPEAR){ int k=add_win(T_APPEAR); if(k>=0)ws[k].ti=0; } else if(a==A_FILES)add_win(T_FILES); else if(a==A_NOTES)add_win(T_NOTES); else if(a==A_CALC)add_win(T_CALC);
  else if(a==A_WMAX){toggle_max(mwin);} else if(a==A_WMIN){ws[mwin].min=1;wdamage(mwin);focus_top();} else if(a==A_WCLOSE)close_win(mwin); damage(0,H-PH,W,PH); }
static void menu_hover(void){ for(int L=menu_open-1;L>=0;L--){ Mn*m=&mn[L]; int k=mhit(m,mx,my); if(k==-2)continue; const MI*it=k>=0?m->it+k:0; if(it&&SEP(it)){it=0;k=-1;}
  if(k!=m->sel){m->sel=k;mdmg();} if(L==0){ if(it&&it->sub){ if(menu_open<2||mn[1].it!=(const MI*)it->sub)open_sub(k); } else if(menu_open==2){mdmg();menu_open=1;} } return; } }
static void menu_click(void){ for(int L=menu_open-1;L>=0;L--){ Mn*m=&mn[L]; int k=mhit(m,mx,my); if(k==-2)continue; if(k<0||SEP(m->it+k))return; const MI*it=m->it+k;
  if(it->sub){open_sub(k);return;} int a=it->act; menu_close(); menu_act(a); return; } menu_close(); }
static void menu_key(int code){ Mn*m=&mn[menu_open-1]; int n=0; for(const MI*i=m->it;i->t;i++)n++;
  if(code==1){menu_close();return;}
  if(code==103||code==108){ int d=code==108?1:-1,k=m->sel<0?(d>0?-1:0):m->sel; for(int t=0;t<n;t++){k=(k+d+n)%n; if(!SEP(m->it+k))break;} m->sel=k; mdmg(); return; }
  if((code==106||code==28)&&m->sel>=0){ const MI*it=m->it+m->sel; if(it->sub){ if(menu_open==1){open_sub(m->sel);mn[1].sel=0;mdmg();} } else if(code==28){int a=it->act;menu_close();menu_act(a);} return; }
  if(code==105&&menu_open==2){mdmg();menu_open=1;} }
static int drag,dwin,dox,doy,rzm,rzx,rzy,rzw,rzh,rmx,rmy;
// tamanho minimo por app (calculadora tem layout fixo e nao redimensiona)
static void minsz(Win*w,int*mw,int*mh){ int t=w->type; *mw=160; *mh=TH+60;
  if(t==T_APPEAR){*mw=520;*mh=TH+456;} else if(t==T_NOTES){*mw=320;*mh=TH+160;} else if(t==T_FILES){*mw=400;*mh=TH+200;} else if(t==T_TERM){*mw=240;*mh=TH+100;} else if(t==T_TASKS){*mw=480;*mh=TH+300;} }
// ao soltar a janela na borda: topo=maximiza, esquerda/direita=metade da tela (restaura com duplo clique no titulo ou botao maximizar)
static void wsnap(int i){ Win*w=&ws[i]; if(!w->used||w->max||w->type==T_CALC)return; int z=my<=2?0:mx<=2?1:mx>=W-3?2:-1; if(z<0)return;
  int mw,mh; minsz(w,&mw,&mh); if(z&&W/2<mw)return; wdamage(i); w->sx=w->x;w->sy=w->y;w->sw=w->w;w->sh=w->h; w->y=0;w->h=H-PH;
  if(z==0){w->x=0;w->w=W;} else {w->w=W/2;w->x=z==1?0:W-W/2;} w->max=1; wdamage(i); damage(0,H-PH,W,PH); }
// redimensionar: bits 1=esq 2=dir 4=topo 8=base (bordas de 4px, cantos de 14px)
static int rzhit(Win*w){ if(w->max||w->min||w->type==T_CALC)return 0; int l=mx-w->x,r=w->x+w->w-1-mx,t=my-w->y,b=w->y+w->h-1-my,m=0; if(l<0||r<0||t<0||b<0)return 0;
  int eh=(t<3||b<4),ev=(l<4||r<4);
  if(l<4||(l<14&&eh))m|=1; if(r<4||(r<14&&eh))m|=2; if(t<3||(t<14&&ev))m|=4; if(b<4||(b<14&&ev))m|=8; if(r<14&&b<14)m|=10; return m; }
static int cur_pick(void){ static const char mp[11]={CU_ARROW,CU_W,CU_E,0,CU_N,CU_NW,CU_NE,0,CU_S,CU_SW,CU_SE}; int m=0;
  if(drag==2)m=rzm; else if(!drag&&!menu_open&&my<H-PH){ int k=pick(mx,my); if(k>=0)m=rzhit(&ws[k]); } return m<11?mp[m]:0; }
static void mouse_btn(int left,int right){
  if(left){
    if(menu_open){menu_click();return;}
    if(my>=H-PH){ int x=164; if(mx<68){ open_menu(0,-1); return; } if(mx>=W-104&&mx<W-80){ wifi_menu(); return; }
      if(mx>=70&&mx<158){ int k=(mx-70)/22; add_win(k==0?T_TERM:k==1?T_FILES:k==2?T_NOTES:T_CALC); damage(0,H-PH,W,PH); return; }
      for(int i=0;i<MAXW;i++)if(ws[i].used){ if(mx>=x&&mx<x+120){ Win*w=&ws[i]; if(w->min){w->min=0;set_focus(i);wdamage(i);} else if(i==focus){w->min=1;wdamage(i);focus_top();} else set_focus(i); damage(0,H-PH,W,PH); return;}  x+=124; } return; }
    int i=pick(mx,my);
    if(i<0&&ilive&&mx>=W-96&&my>=16&&my<74){ int o=-1; for(int q=0;q<MAXW;q++)if(ws[q].used&&ws[q].type==T_INST)o=q; if(o<0)add_win(T_INST); else {ws[o].min=0;set_focus(o);} damage(0,0,W,H); return; }
    if(i<0){ int k=-1; for(int q=0;q<3;q++)if(mx>=DIX(q)&&mx<DIX(q)+64&&my>=DIY(q)&&my<DIY(q)+52)k=q;
      if(dsel>=0&&dsel!=k)ddmg(dsel); if(k>=0){ long t=ms(); dsel=k; ddmg(k); if(k==dk&&t-dt<500){dk=-1;drag=0;add_win(k==0?T_FILES:k==1?T_TERM:T_NOTES);damage(0,H-PH,W,PH);return;} dk=k;dt=t; drag=3;dwin=k;dox=mx-dpx[k];doy=my-dpy[k];dmv=0; } else dsel=-1; set_focus(-1); return; }
    if(dsel>=0){ddmg(dsel);dsel=-1;} set_focus(i); Win*w=&ws[i]; damage(0,H-PH,W,PH);
    { int m=rzhit(w); if(m){ drag=2;dwin=i;rzm=m;rzx=w->x;rzy=w->y;rzw=w->w;rzh=w->h;rmx=mx;rmy=my; return; } }
    if(my<w->y+TH){ int k=(w->x+w->w-mx-1)/20; if(mx>=w->x+w->w-61){ if(k==0)close_win(i); else if(k==1)toggle_max(i); else {w->min=1;wdamage(i);focus_top();} damage(0,H-PH,W,PH); return; }
      { long t=ms(); if(tw==i&&t-tl<400){tl=0;toggle_max(i);damage(0,H-PH,W,PH);return;} tw=i;tl=t; } if(!w->max){drag=1;dwin=i;dox=mx-w->x;doy=my-w->y;} }
    else app_click(i);
  }
  if(right&&!menu_open&&my<H-PH){ int k=pick(mx,my); if(k<0)open_menu(mx,my); else if(my<ws[k].y+TH){ set_focus(k); mwin=k; open_menu_w(m_win,mx,my); }
    else if(ws[k].type==T_FILES){ Win*w=&ws[k]; Fm*f=&fm[w->ti]; int top=w->y+TH+30; if(mx>=w->x+122&&my>=top&&my<w->y+w->h-20){ set_focus(k); mwin=k; int i=f->top+(my-top)/20; f->sel=i<f->ne?i:-1; wdamage(k); damage(0,H-PH,W,PH); open_menu_w(m_file,mx,my); } } }
}
static void mouse_move(int dx,int dy){ mx+=dx;my+=dy;if(mx<0)mx=0;if(my<0)my=0;if(mx>=W)mx=W-1;if(my>=H)my=H-1;
  if(drag==3){ int k=dwin,nx=mx-dox,ny=my-doy; if(nx<16)nx=16; if(ny<0)ny=0; if(nx>W-48)nx=W-48; if(ny>H-PH-52)ny=H-PH-52;
    if(nx!=dpx[k]||ny!=dpy[k]){ ddmg(k); dpx[k]=nx;dpy[k]=ny; ddmg(k); dk=-1; dmv=1; } menu_hover(); return; }
  if(drag&&ws[dwin].used){ Win*w=&ws[dwin]; wdamage(dwin); if(drag==1){w->x=mx-dox;w->y=my-doy;if(w->y<0)w->y=0;if(w->y>H-PH-TH)w->y=H-PH-TH;} else { int ddx=mx-rmx,ddy=my-rmy,nx=rzx,ny=rzy,nw=rzw,nh=rzh;
      int mw,mh; minsz(w,&mw,&mh);
      if(rzm&2)nw=rzw+ddx; if(rzm&1)nw=rzw-ddx; if(nw<mw)nw=mw; if(rzm&1){ nx=rzx+rzw-nw; if(nx<0){nx=0;nw=rzx+rzw;} } else if(nx+nw>W)nw=W-nx; if(nw<mw)nw=mw;
      if(rzm&8)nh=rzh+ddy; if(rzm&4)nh=rzh-ddy; if(nh<mh)nh=mh; if(rzm&4){ ny=rzy+rzh-nh; if(ny<0){ny=0;nh=rzy+rzh;} } else if(ny+nh>H-PH)nh=H-PH-ny; if(nh<mh)nh=mh;
      w->x=nx;w->y=ny;w->w=nw;w->h=nh; } wdamage(dwin); }
  ccur=cur_pick(); menu_hover(); }
static int hkey,hnext;
static long ms(void){ long t[2]; S2(265,0,t); return t[0]*1000+t[1]/1000000; }
static void key_act(int code){
  if(alt&&code==59){ if(menu_open)menu_close(); else open_menu(0,-1); return; } if(menu_open){menu_key(code);return;}
  if(alt&&ctrl&&code==14){quit_req=1;return;} if(alt&&ctrl&&code==20){add_win(T_TERM);return;} if(alt&&ctrl&&code==83){add_win(T_TASKS);return;} if(alt&&ctrl&&code==37){abnt2=!abnt2;return;}
  if(alt&&code==62){ if(focus>=0)close_win(focus); damage(0,H-PH,W,PH); return; }
  if(alt&&code==15){ for(int k=0;k<nz;k++){int i=zo[k];if(!ws[i].min&&i!=focus){set_focus(i);damage(0,H-PH,W,PH);break;}} return; }
  if(focus>=0&&!alt){ int ty=ws[focus].type; if(ty==T_TERM)term_key(focus,code); else if(ty>=T_NOTES)app_key(focus,code); } }
static void key_ev(int code,int val){
  if(focus>=0&&ws[focus].used&&ws[focus].type==T_GBA){ int b=code==44?1:code==45?2:code==14?4:code==28?8:code==106?16:code==105?32:code==103?64:code==108?128:code==31?256:code==30?512:0;
    if(b){ if(val)gkeys|=b; else gkeys&=~b; gba_send(); return; }
    if(code==1&&val==1){ close_win(focus); damage(0,H-PH,W,PH); return; } }
  if(code==42||code==54)shift=val; else if(code==29||code==97)ctrl=val; else if(code==56)alt=val; else if(code==100)altgr=val;
  else if(code==58){ if(val)caps=!caps; }
  else if(val==1){ key_act(code); hkey=code; hnext=(int)ms()+400; if(code!=15&&code!=62&&code!=59)return; hkey=0; }
  if(val==0&&code==hkey)hkey=0; }

int cmain(void){
  kinit(); uid_=(int)S0(24); long fb0=S2(5,"/dev/fb0",2); if(fb0<0)return 1; vfd=fb0;
  u8 v[160],f[68]; if(S3(54,fb0,0x4600,v)<0||S3(54,fb0,0x4602,f)<0)return 2;
  W=*(int*)(v+0);H=*(int*)(v+4); int bpp=*(int*)(v+24); PITCH=*(int*)(f+44); if(bpp!=32)return 3;
  if(S3(54,fb0,0x46F0,font)<0)return 4;
  fb=(u32*)sc(192,0,PITCH*H,3,1,fb0,0); if((long)fb<0&&(long)fb>-4096)return 5;
  scn=(u32*)sc(192,0,W*H*4,3,0x22,-1,0); if((long)scn<0&&(long)scn>-4096)return 6;
  long ke=S2(5,"/dev/input/event0",0),me=S2(5,"/dev/input/event1",0);
  ilive=S3(500,2,0,0)==1;
  mx=W/2;my=H/2; setwp(1); damage(0,0,W,H); focus=-1; render(); ox=mx;oy=my;
  int last=0;
  while(!quit_req){
    struct{int fd;short ev,rev;}p[2]={{(int)ke,1,0},{(int)me,1,0}}; int to=istep==4?1:hkey?20:gpid>0?30:250;
    if(istep==4){ itick(); damage(0,0,W,H); }
    S3(168,p,2,to); int moved=0,dxs=0,dys=0;
    for(int d=0;d<2;d++)if(p[d].rev&1){ u8 b[16*32]; long n=S3(3,p[d].fd,b,sizeof b); for(long o=0;o+16<=n;o+=16){ unsigned short ty=*(unsigned short*)(b+o+8),cd=*(unsigned short*)(b+o+10); int val=*(int*)(b+o+12);
      if(d==0&&ty==1)key_ev(cd,val);
      else if(d==1){ if(ty==2){ if(cd==0)dxs+=val; else if(cd==1)dys+=val; else if(cd==8)wheel(val); moved=1; }
        else if(ty==1&&(cd==0x110||cd==0x111)){ if(moved){mouse_move(dxs,dys);dxs=dys=0;moved=0;} if(val){mouse_btn(cd==0x110,cd==0x111);} else if(cd==0x110){ if(drag==3)snap(dwin); else if(drag==1)wsnap(dwin); drag=0; } } } } }
    if(moved){ int ax=dxs<0?-dxs:dxs,ay=dys<0?-dys:dys; if(ax>10)dxs*=2; if(ay>10)dys*=2; mouse_move(dxs,dys); }
    if(gpid>0){ int st;
      if(S3(114,gpid,&st,1)==gpid){ gpid=0; S1(6,gfd); S1(6,gkfd); gfd=gkfd=-1; for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_GBA){ close_win(i); damage(0,H-PH,W,PH); } }
      else { S3(19,gfd,0,0); if(S3(3,gfd,gbuf,sizeof gbuf)==sizeof gbuf) for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_GBA&&!ws[i].min)wdamage(i); } }
    if(hkey&&(int)ms()>=hnext){ key_act(hkey); hnext=(int)ms()+35; }
    { int b=(ms()/500)&1?0:1; if(b!=bl){bl=b; if(focus>=0&&ws[focus].type==T_TERM&&!ws[focus].min)wdamage(focus);} }
    u32 t=now(); if((int)t!=last){ last=(int)t; if(!(t&1)&&wf_read())damage(W-110,H-PH,36,PH); damage(W-90,H-PH,90,PH); for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_TASKS&&!ws[i].min){ tasks_refresh(ws[i].ti); wdamage(i); } for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_CLOCK&&!ws[i].min)wdamage(i); }
    if(mx!=ox||my!=oy){damage(ox-CS,oy-CS,2*CS,2*CS);damage(mx-CS,my-CS,2*CS,2*CS);} if(dx1>dx0){render();ox=mx;oy=my;}
  }
  if(gpid>0)gba_stop(); S1(6,fb0); return 0; }
__asm__(".globl _start\n_start:\n xor %ebp,%ebp\n call cmain\n mov %eax,%ebx\n mov $1,%eax\n int $0x80\n");
