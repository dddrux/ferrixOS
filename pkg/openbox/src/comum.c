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
typedef struct{char b[NB];int n,cur,top,dirty,cut;char path[96];}Note; static Note nt[2];
static int ncols(Win*w){int c=(w->w-12)/8;return c<8?8:c;}
static int nrows(Win*w){int r=(w->h-TH-48)/16;return r<1?1:r;}
