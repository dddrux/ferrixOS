/* Logica pura do app Arquivos (sem syscalls): ordenacao, busca incremental, historico e tamanho legivel.
   Testada no PC: gcc -o /tmp/fmlogic_test tests/fmlogic_test.c && /tmp/fmlogic_test   (usa u8, slen, seq, scpy do rx.c) */
#define HN 8
typedef struct{ char h[HN][96]; int n,i; } Hist;   /* historico de pastas: n entradas, i = posicao atual */
static void hist_push(Hist*H,const char*old,const char*now){
  if(!H->n){ scpy(H->h[0],old,96); H->n=1; H->i=0; }
  if(seq(H->h[H->i],now))return;
  H->n=H->i+1;                                        /* navegar de novo descarta o "avancar" */
  if(H->n==HN){ for(int k=1;k<HN;k++)scpy(H->h[k-1],H->h[k],96); H->n--; }
  scpy(H->h[H->n],now,96); H->i=H->n; H->n++; }
static int hist_step(Hist*H,int dir,char*out){          /* dir -1 = voltar, +1 = avancar; 1 se andou */
  int j=H->i+dir; if(H->n==0||j<0||j>=H->n)return 0; H->i=j; scpy(out,H->h[j],96); return 1; }

static char lc_(char c){ return c>='A'&&c<='Z'?c+32:c; }
static const char*fm_ext(const char*n){ const char*e=0; for(int i=1;n[i];i++)if(n[i]=='.')e=n+i+1; return e?e:""; }   /* ".bashrc" nao tem extensao */
static int ci_cmp(const char*a,const char*b){ while(*a&&lc_(*a)==lc_(*b)){a++;b++;} return lc_(*a)-lc_(*b); }
/* k: 0 nome, 1 tamanho (maior primeiro), 2 tipo (extensao, depois nome). Pastas sempre antes. <0: a vem antes de b */
static int fm_cmp(int k,int da,const char*na,long sa,int db,const char*nb,long sb){
  if(da!=db)return da?-1:1; int r=0;
  if(!da&&k==1){ if(sa!=sb)return sa>sb?-1:1; } else if(!da&&k==2){ r=ci_cmp(fm_ext(na),fm_ext(nb)); if(r)return r; }
  return ci_cmp(na,nb); }
static void fm_sort(char(*n)[64],u8*d,long*sz,int ne,int k){   /* insercao estavel: ne <= 80 */
  for(int i=1;i<ne;i++){ char t[64]; scpy(t,n[i],64); u8 td=d[i]; long ts=sz[i]; int j=i-1;
    while(j>=0&&fm_cmp(k,d[j],n[j],sz[j],td,t,ts)>0){ scpy(n[j+1],n[j],64); d[j+1]=d[j]; sz[j+1]=sz[j]; j--; }
    scpy(n[j+1],t,64); d[j+1]=td; sz[j+1]=ts; } }
/* busca incremental: proxima entrada (a partir de `from`, com volta) cujo nome comeca com `pre`, sem distinguir maiusculas; -1 se nao ha */
static int ta_find(char(*n)[64],int ne,int from,const char*pre){
  int pl=slen(pre); if(!pl||ne<=0)return -1;
  for(int s=0;s<ne;s++){ int k=(from+s)%ne; if(k<0)k+=ne; int ok=1; for(int i=0;i<pl;i++)if(lc_(n[k][i])!=lc_(pre[i])){ok=0;break;} if(ok)return k; } return -1; }
/* tamanho legivel: "532 B", "1,5 KB", "12 MB" */
static void fm_fmt(long v,char*o){ char t[12]; int l=0; const char*u=" B";
  if(v<1024){ utoa((u32)v,t); } else { long q=v; int fr=0; u=" KB"; q=v>>10; fr=(int)((v&1023)*10>>10); if(q>=1024){ u=" MB"; fr=(int)((q&1023)*10>>10); q>>=10; } utoa((u32)q,t); if(q<10&&fr){ l=slen(t); t[l]=','; t[l+1]='0'+fr; t[l+2]=0; } }
  scpy(o,t,12); l=slen(o); scpy(o+l,u,12-l); }
