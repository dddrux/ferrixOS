// P16: associacoes "Abrir com" (parte pura, sem syscalls: testada no PC por tests/assoc_test.c).
// Formato dos arquivos /etc/abrir-com (sistema) e /home/live/.config/abrir-com (usuario): uma linha `ext=app`; `#` comenta.
// O usuario vence o sistema. Precisa de slen/seq/scpy (rx.c).
enum{AP_NOTAS,AP_GBA,AP_WALL,AP_EPE,AP_N}; enum{AC_MAX=24};
static const char*const ap_id[AP_N]={"notas","gba","papel","epe"};
static const char*const ap_nm[AP_N]={"Notas","GBA","Papel de parede","Instalar app (.epe)"};
static const char*const ap_ex[AP_N]={" txt md c h rs sh conf cfg ini log csv json xml html css py "," gba agb "," ppm ", " epe "};
typedef struct{char e[8],a;}AcEnt; typedef struct{AcEnt t[AC_MAX];int n;}AcT; static AcT ac_sys,ac_usr;
// extensao em minusculas (so [a-z0-9_+-], ate 7); "" se nao houver ou for invalida
static void ac_ext(const char*nm,char*o){ int l=slen(nm),d=-1; for(int i=l-1;i>0;i--)if(nm[i]=='.'){d=i;break;} o[0]=0; if(d<0||l-d-1<1||l-d-1>7)return;
  int k=0; for(int i=d+1;i<l;i++){ char c=nm[i]; if(c>='A'&&c<='Z')c+=32; if(!((c>='a'&&c<='z')||(c>='0'&&c<='9')||c=='_'||c=='+'||c=='-')){o[0]=0;return;} o[k++]=c; } o[k]=0; }
static int ap_find(const char*s,int n){ for(int a=0;a<AP_N;a++){ int i=0; while(i<n&&ap_id[a][i]&&ap_id[a][i]==s[i])i++; if(i==n&&!ap_id[a][i])return a; } return -1; }
static int ap_acc(int a,const char*e){ if(!e[0])return a==AP_NOTAS; const char*s=ap_ex[a]; int l=slen(e); for(;*s;s++){ if(*s!=' ')continue; int i=0; while(i<l&&s[1+i]==e[i])i++; if(i==l&&s[1+l]==' ')return 1; } return 0; }
static void ac_put(AcT*T,const char*e,int a){ for(int i=0;i<T->n;i++)if(seq(T->t[i].e,e)){T->t[i].a=a;return;} if(T->n<AC_MAX){ scpy(T->t[T->n].e,e,8); T->t[T->n].a=a; T->n++; } }
static void ac_parse(AcT*T,const char*b,int n){ T->n=0; int i=0; while(i<n){ int s=i; while(i<n&&b[i]!='\n')i++; int e=i; i++; while(s<e&&(b[s]==' '||b[s]=='\t'||b[s]=='\r'))s++; while(e>s&&(b[e-1]==' '||b[e-1]=='\t'||b[e-1]=='\r'))e--;
    if(s>=e||b[s]=='#')continue; int q=s; while(q<e&&b[q]!='=')q++; if(q>=e||q==s||q-s>7)continue; char x[8]; int k=0,ok=1; for(int j=s;j<q;j++){ char c=b[j]; if(c>='A'&&c<='Z')c+=32; if(!((c>='a'&&c<='z')||(c>='0'&&c<='9')||c=='_'||c=='+'||c=='-'))ok=0; x[k++]=c; } x[k]=0;
    int a=ap_find(b+q+1,e-q-1); if(ok&&a>=0)ac_put(T,x,a); } }
// app padrao embutido: o primeiro que aceita a extensao; sem nenhum, Notas
static int ac_def(const char*e){ for(int a=0;a<AP_N;a++)if(ap_acc(a,e)&&a!=AP_NOTAS)return a; return AP_NOTAS; }
static int ac_res(const char*e){ if(e[0]){ for(int i=0;i<ac_usr.n;i++)if(seq(ac_usr.t[i].e,e))return ac_usr.t[i].a; for(int i=0;i<ac_sys.n;i++)if(seq(ac_sys.t[i].e,e))return ac_sys.t[i].a; } return ac_def(e); }
// candidatos para o submenu: quem aceita a extensao (o padrao primeiro); Notas sempre entra no fim ("como texto")
static int ac_cand(const char*e,int*o){ int n=0,d=ac_res(e); o[n++]=d; for(int a=0;a<AP_N;a++)if(a!=d&&ap_acc(a,e)&&a!=AP_NOTAS)o[n++]=a; if(d!=AP_NOTAS)o[n++]=AP_NOTAS; return n; }
static int ac_ser(char*o,int max){ int l=0; const char*h="# usado por Abrir com (ext=app)\n"; for(;*h&&l<max-1;)o[l++]=*h++; for(int i=0;i<ac_usr.n;i++){ int need=slen(ac_usr.t[i].e)+slen(ap_id[(int)ac_usr.t[i].a])+2; if(l+need>=max)break; for(const char*s=ac_usr.t[i].e;*s;)o[l++]=*s++; o[l++]='='; for(const char*s=ap_id[(int)ac_usr.t[i].a];*s;)o[l++]=*s++; o[l++]='\n'; } o[l]=0; return l; }
