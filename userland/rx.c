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
// por palavras de 4 bytes (movsl/stosl): no C7, movsb/stosb byte a byte e bem mais lento
void*memcpy(void*d,const void*s,unsigned n){void*r=d;unsigned q=n>>2;__asm__ volatile("rep movsl":"+D"(d),"+S"(s),"+c"(q)::"memory");q=n&3;__asm__ volatile("rep movsb":"+D"(d),"+S"(s),"+c"(q)::"memory");return r;}
void*memset(void*d,int c,unsigned n){void*r=d;unsigned q=n>>2,v=(c&255)*0x01010101u;__asm__ volatile("rep stosl":"+D"(d),"+c"(q):"a"(v):"memory");q=n&3;__asm__ volatile("rep stosb":"+D"(d),"+c"(q):"a"(v):"memory");return r;}
void*memmove(void*d,const void*s,unsigned n){ u8*a=d;const u8*b=s; if(a<=b||a>=b+n)return memcpy(d,s,n);   // sem sobreposicao perigosa: movsl para frente
  a+=n;b+=n; unsigned t=n&3,q=n>>2; while(t--)*--a=*--b;   // sobrepoe com d>s: de tras para frente (resto de bytes, depois palavras com DF=1); o scroll do terminal move ~60 KB por linha
  if(q){ a-=4;b-=4; __asm__ volatile("std\n\trep movsl\n\tcld":"+D"(a),"+S"(b),"+c"(q)::"memory"); } return d; }
static int slen(const char*s){int n=0;while(s[n])n++;return n;}
static int seq(const char*a,const char*b){while(*a&&*a==*b){a++;b++;}return *a==*b;}
static void scpy(char*d,const char*s,int max){int i=0;for(;i<max-1&&s[i];i++)d[i]=s[i];d[i]=0;}
static char*utoa(u32 v,char*o){char t[12];int n=0;do{t[n++]='0'+v%10;v/=10;}while(v);int i=0;while(n)o[i++]=t[--n];o[i]=0;return o;}

enum{T_TERM,T_CLOCK,T_ABOUT,T_NOTES,T_CALC,T_FILES,T_APPEAR,T_TASKS,T_GBA,T_INST,T_ERR}; enum{TH=20,PH=28,MAXW=10,TL=300,TC=100,MAXT=4};
static int W,H,PITCH; static int fon,fpg,px0,py0,px1,py1;   // fon: 2 paginas no fb (troca sem tearing); fpg: pagina visivel; px*: retangulo sujo do quadro anterior
static u32*fb,*scn; static u8 font[4096];
static int cx0,cy0,cx1,cy1;                       // retangulo de recorte
static int dx0,dy0,dx1,dy1;                        // area suja (dx1<=dx0 = limpa)
static void damage(int x,int y,int w,int h){ int x1=x+w,y1=y+h; if(x<0)x=0; if(y<0)y=0; if(x1>W)x1=W; if(y1>H)y1=H; if(x1<=x||y1<=y)return;
  if(dx1<=dx0){dx0=x;dy0=y;dx1=x1;dy1=y1;return;} if(x<dx0)dx0=x; if(y<dy0)dy0=y; if(x1>dx1)dx1=x1; if(y1>dy1)dy1=y1; }
static u32 acc=0x4a6fa5; 
#define NACC 18
static const u32 accs[NACC]={0x4a6fa5,0x2563eb,0x0891b2,0x2f8f9d,0x0f766e,0x3b8f55,0x65a30d,0xa16207,0xc7782e,0xdc5a1f,0xa84a4a,0xbe123c,0xc2397a,0xa21caf,0x8a5fb5,0x5b4bd1,0x475569,0x7c5a43}; static int isacc(u32 c){for(int i=0;i<NACC;i++)if(c==accs[i])return 1;return 0;}
static int light,wp; static u32 lf; // tema claro; papel de parede (0=gradiente); ultimo fundo pintado (decide cor do texto branco)
static u32 th(u32 c){ if(!light||c==0||c==0xf4f4f0||c==0x202020||c==acc||isacc(c)||c==0xa84a4a||c==0x3b8f55||c==0x2f4468)return c;
  { static const u32 lt[][2]={{0x1e232b,0xe8ebf0},{0x2d343f,0xd8dde5},{0x3a424f,0xc2c9d4},{0x252a33,0xf8f9fb},{0x434c5a,0xa9b2bf},{0x3a404a,0xcdd3dc},{0x14181e,0x9aa4b2}}; for(int i=0;i<7;i++)if(c==lt[i][0])return lt[i][1]; }
  if(c==0x7fd0ff)return 0x1f6fa8; if(c==0x7fffff)return 0x1b7f8f; if(c==0x55ff55)return 0x1e7b34; if(c==0x6aa0ff)return 0x2a5fc0;
  int r=c>>16&255,g=c>>8&255,b=c&255,mx=r>g?r:g,mn=r<g?r:g; if(b>mx)mx=b; if(b<mn)mn=b; if(mx-mn>=0x30)return c;
  int v=(r+g+b)/3,L=255-v,o[3]={r-v+L,g-v+L,b-v+L}; for(int i=0;i<3;i++)o[i]=o[i]<0?0:o[i]>255?255:o[i]; return o[0]<<16|o[1]<<8|o[2]; }
static void rfill(int x,int y,int w,int h,u32 c){ int x1=x+w,y1=y+h; if(x<cx0)x=cx0; if(y<cy0)y=cy0; if(x1>cx1)x1=cx1; if(y1>cy1)y1=cy1;
  if(x1>x)for(int j=y;j<y1;j++){u32*p=scn+j*W+x;unsigned n=x1-x;__asm__ volatile("rep stosl":"+D"(p),"+c"(n):"a"(c):"memory");} }
static void fill(int x,int y,int w,int h,u32 c){ lf=c; rfill(x,y,w,h,th(c)); }
// ---- fontes (P04/P00): atlas de subpixel LCD (3 bytes R,G,B por pixel) gerados por tools/mkfont.py; ASCII 32..126, s==1. Outros caracteres/escalas usam a fonte bitmap 8x16 do kernel ----
extern const u8 fui[],fmono[],flogo[];
__asm__(".pushsection .rodata\n.balign 4\n.globl fui\nfui:\n.incbin \"userland/fonte-ui.bin\"\n.globl fmono\nfmono:\n.incbin \"userland/fonte-mono.bin\"\n.globl flogo\nflogo:\n.incbin \"userland/logo.bin\"\n.popsection");
static unsigned short fuo[96];   // deslocamento de cada glifo do UI (proporcional) dentro de fui; fuo[95]=fim
static u32 ab(u32 d,u32 f,u32 a){ a+=a>>7; u32 rb=(((d&0xff00ff)*(256-a)+(f&0xff00ff)*a)>>8)&0xff00ff,g=(((d&0xff00)*(256-a)+(f&0xff00)*a)>>8)&0xff00; return rb|g; }
static int lcd=1;   // suavizacao de subpixel (estilo ClearType): 1=LCD ordem RGB, 2=LCD ordem BGR, 0=cinza (media dos 3 canais)
static u32 abc(u32 d,u32 f,u32 r,u32 g,u32 b){ r+=r>>7; g+=g>>7; b+=b>>7; return (((((d>>16&255)*(256-r)+(f>>16&255)*r)>>8)<<16)|((((d>>8&255)*(256-g)+(f>>8&255)*g)>>8)<<8)|(((d&255)*(256-b)+(f&255)*b)>>8)); }   // mistura com alfa por canal
static u32 fcol(u32 fg){ if(!light)return fg; if(fg!=0xffffff)return th(fg); u32 b=th(lf); return (((b>>16&255)*2+(b>>8&255)*5+(b&255))/8)>150?0x15181c:0xffffff; }   // texto branco vira escuro so se o fundo pintado e claro
static void gal(int x,int y,const u8*a,int w,u32 f){ if(y>=cy1||y+16<=cy0||x>=cx1||x+w<=cx0)return;
  for(int r=0;r<16;r++){ int yy=y+r; if(yy<cy0||yy>=cy1)continue; u32*p=scn+yy*W; const u8*q=a+r*w*3; for(int c=0;c<w;c++,q+=3){ int xx=x+c; if(xx<cx0||xx>=cx1)continue; u32 ar=q[0],ag=q[1],ab_=q[2]; if(!(ar|ag|ab_))continue;
    if(!lcd)ar=ag=ab_=(ar+ag+ab_)/3; else if(lcd==2){ u32 t=ar; ar=ab_; ab_=t; }
    p[xx]=(ar>250&&ag>250&&ab_>250)?f:abc(p[xx],f,ar,ag,ab_); } } }
static int uadv(u8 ch){ if(ch<32||ch>126)return 8; if(!fuo[95]){ unsigned short o=95; for(int i=0;i<95;i++){ fuo[i]=o; o+=fui[i]*48; } fuo[95]=o; } return fui[ch-32]; }
static void gch(int x,int y,u8 ch,u32 fg,long bg,int s){ if(x>=cx1||y>=cy1||x+8*s<=cx0||y+16*s<=cy0)return; if(bg>=0)fill(x,y,8*s,16*s,bg);
  u32 f=fcol(fg); if(s==1&&ch>=32&&ch<=126){ gal(x,y,fmono+(ch-32)*384,8,f); return; }
  const u8*g=font+ch*16; for(int r=0;r<16;r++){u8 b=g[r];if(!b)continue;for(int c=0;c<8;c++)if(b&(0x80>>c))rfill(x+c*s,y+r*s,s,s,f);} }
static void text(int x,int y,const char*t,u32 fg,long bg,int s){
  if(s!=1){ for(;*t;t++,x+=8*s)gch(x,y,(u8)*t,fg,bg,s); return; }
  for(;*t;t++){ u8 c=*t; int w=uadv(c); if(c<32||c>126){ gch(x,y,c,fg,bg,1); x+=8; continue; }
    if(bg>=0)fill(x,y,w,16,bg); if(x<cx1&&y<cy1)gal(x,y,fui+fuo[c-32],w,fcol(fg)); x+=w; } }
static int txw(const char*t){ int n=0; for(;*t;t++)n+=uadv((u8)*t); return n; }
static u32 mix(u32 a,u32 b,int t){ int r=((a>>16&255)*(256-t)+(b>>16&255)*t)>>8,g=((a>>8&255)*(256-t)+(b>>8&255)*t)>>8,l=((a&255)*(256-t)+(b&255)*t)>>8; return r<<16|g<<8|l; }   // t 0..256: a->b
static int ui_cant=3,ui_barra=0,ui_real=0; // Personalizar: cantos (0 retos,1 cortados,2 arredondados), cor da barra, realce na barra
static int drag,dwin; static u32*dcache; static int dck=-1,dcw,dch; // arrasto: janela arrastada vira bitmap em cache (dck=indice) e so e colada, sem redesenhar o conteudo
static int rz_on=1,rz_ok=1,rz_t; static u32 rz_w,rz_h; // QEMU: desktop acompanha o tamanho da janela (EDID via FBIO_RESIZE)
static const u8 rq[9]={0,150,240,150,255,255,240,255,255}; // cobertura do canto (raio 3) com antialiasing
static void cpx(int x,int y,u32 c,u32 a){ if(!a||x<cx0||x>=cx1||y<cy0||y>=cy1)return; scn[y*W+x]=a>=255?c:ab(scn[y*W+x],c,a); }
static void rbox(int x,int y,int w,int h,u32 c){ if(ui_cant==3&&w>=8&&h>=8){ fill(x+3,y,w-6,h,c); fill(x,y+3,3,h-6,c); fill(x+w-3,y+3,3,h-6,c); u32 t=th(c); for(int j=0;j<3;j++)for(int i=0;i<3;i++){ u32 a=rq[j*3+i]; cpx(x+i,y+j,t,a); cpx(x+w-1-i,y+j,t,a); cpx(x+i,y+h-1-j,t,a); cpx(x+w-1-i,y+h-1-j,t,a); } return; } if(ui_cant==0){ fill(x,y,w,h,c); return; } if(ui_cant==2&&w>6&&h>6){ fill(x+2,y,w-4,h,c); fill(x+1,y+1,1,h-2,c); fill(x+w-2,y+1,1,h-2,c); fill(x,y+2,1,h-4,c); fill(x+w-1,y+2,1,h-4,c); return; } fill(x+1,y,w-2,h,c); fill(x,y+1,1,h-2,c); fill(x+w-1,y+1,1,h-2,c); }   // retangulo de cantos cortados
static void tfit(char*d,const char*s,int px,int n){ int i=0,w=0; for(;s[i]&&i<n-4;i++){ int a=uadv((u8)s[i]); if(w+a>px)break; d[i]=s[i]; w+=a; }   // copia cabendo em px; trunca com ...
  if(s[i]){ int p=uadv('.')*3; while(i>0&&w+p>px){ i--; w-=uadv((u8)d[i]); } d[i++]='.'; d[i++]='.'; d[i++]='.'; } d[i]=0; }   // largura em pixels de um texto s==1
static void box(int x,int y,int w,int h,u32 c){ u32 s=lf; fill(x,y,w,1,c);fill(x,y+h-1,w,1,c);fill(x,y,1,h,c);fill(x+w-1,y,1,h,c); lf=s; }   // borda nao muda o fundo de referencia do texto (tema claro)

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

#include "modo.h"
#include "quadro.h"
#include "../pkg/openbox/src/senha.h"
#include "../pkg/openbox/src/janelas.c"
#include "../pkg/terminal/src/vt.c"
#include "../pkg/openbox/src/gerente.c"
#include "../pkg/terminal/src/comandos.c"
#include "../pkg/openbox/src/comum.c"
#include "../pkg/notas/src/notas.c"
#include "../pkg/arquivos/src/fmlogic.h"
#include "../pkg/calculadora/src/calc.c"
#include "../pkg/arquivos/src/arquivos.c"
#include "../pkg/instalador/src/instalador.c"
#include "../pkg/openbox/src/apps.c"
#include "../pkg/configuracoes/src/config.c"
#include "../pkg/tarefas/src/tarefas.c"
#include "../pkg/openbox/src/cliques.c"
#include "../pkg/openbox/src/desenho.c"
#include "../pkg/openbox/src/wallpaper.c"
#include "../pkg/openbox/src/abertura.c"
#include "../pkg/arquivos/src/abrircom.c"
#include "../pkg/openbox/src/entrada.c"
