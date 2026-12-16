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
  if(x1>x)for(int j=y;j<y1;j++){u32*p=scn+j*W+x;unsigned n=x1-x;__asm__ volatile("rep stosl":"+D"(p),"+c"(n):"a"(c):"memory");} }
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

#include "../pkg/openbox/src/janelas.c"
#include "../pkg/terminal/src/vt.c"
#include "../pkg/openbox/src/gerente.c"
#include "../pkg/terminal/src/comandos.c"
#include "../pkg/openbox/src/comum.c"
#include "../pkg/notas/src/notas.c"
#include "../pkg/calculadora/src/calc.c"
#include "../pkg/arquivos/src/arquivos.c"
#include "../pkg/instalador/src/instalador.c"
#include "../pkg/openbox/src/apps.c"
#include "../pkg/configuracoes/src/config.c"
#include "../pkg/tarefas/src/tarefas.c"
#include "../pkg/openbox/src/cliques.c"
#include "../pkg/openbox/src/desenho.c"
#include "../pkg/openbox/src/wallpaper.c"
#include "../pkg/openbox/src/entrada.c"
