// gcc -o /tmp/fmlogic_test tests/fmlogic_test.c && /tmp/fmlogic_test   (testa pkg/arquivos/src/fmlogic.h no PC)
#include <stdio.h>
#include <string.h>
typedef unsigned char u8; typedef unsigned int u32;
static int slen(const char*s){int n=0;while(s[n])n++;return n;}
static int seq(const char*a,const char*b){while(*a&&*a==*b){a++;b++;}return *a==*b;}
static void scpy(char*d,const char*s,int max){int i=0;for(;i<max-1&&s[i];i++)d[i]=s[i];d[i]=0;}
static char*utoa(u32 v,char*o){char t[12];int n=0;do{t[n++]='0'+v%10;v/=10;}while(v);int i=0;while(n)o[i++]=t[--n];o[i]=0;return o;}
#include "../pkg/arquivos/src/fmlogic.h"
static int fails; static void T(int c,const char*m){ if(!c){printf("FALHOU: %s\n",m);fails++;} }
int main(void){ char o[16], p[96];
  fm_fmt(0,o); T(!strcmp(o,"0 B"),"0"); fm_fmt(532,o); T(!strcmp(o,"532 B"),"532"); fm_fmt(1536,o); T(!strcmp(o,"1,5 KB"),"1,5 KB"); fm_fmt(20480,o); T(!strcmp(o,"20 KB"),"20 KB");
  fm_fmt(3L<<20,o); T(!strcmp(o,"3 MB"),"3 MB"); fm_fmt((5L<<20)+(512L<<10),o); T(!strcmp(o,"5,5 MB"),"5,5 MB");
  { char n[5][64]={"zeta.txt","Alfa.c","docs","beta.c","img"}; u8 d[5]={0,0,1,0,1}; long s[5]={10,300,0,20,0};
    fm_sort(n,d,s,5,0); T(!strcmp(n[0],"docs")&&!strcmp(n[1],"img")&&!strcmp(n[2],"Alfa.c")&&!strcmp(n[3],"beta.c")&&!strcmp(n[4],"zeta.txt"),"nome: pastas antes, sem maiuscula");
    fm_sort(n,d,s,5,1); T(!strcmp(n[2],"Alfa.c")&&!strcmp(n[3],"beta.c")&&!strcmp(n[4],"zeta.txt")&&s[2]==300,"tamanho: maior primeiro, sz acompanha");
    fm_sort(n,d,s,5,2); T(!strcmp(n[2],"Alfa.c")&&!strcmp(n[3],"beta.c")&&!strcmp(n[4],"zeta.txt"),"tipo: .c antes de .txt"); T(d[0]&&d[1]&&!d[2],"flags d acompanham"); }
  T(!strcmp(fm_ext(".bashrc"),"")&&!strcmp(fm_ext("a.tar.gz"),"gz")&&!strcmp(fm_ext("Makefile"),""),"ext");
  { char n[4][64]={"alfa","Beta","bravo","zulu"}; T(ta_find(n,4,0,"b")==1,"b -> Beta"); T(ta_find(n,4,2,"b")==2,"a partir de 2"); T(ta_find(n,4,3,"b")==1,"com volta"); T(ta_find(n,4,0,"br")==2,"prefixo br"); T(ta_find(n,4,0,"x")==-1,"sem match"); T(ta_find(n,4,0,"")==-1,"vazio"); }
  { Hist H; memset(&H,0,sizeof H); hist_push(&H,"/home","/home/a"); hist_push(&H,"/home/a","/home/a/b");
    T(hist_step(&H,-1,p)&&!strcmp(p,"/home/a"),"voltar 1"); T(hist_step(&H,-1,p)&&!strcmp(p,"/home"),"voltar 2"); T(!hist_step(&H,-1,p),"sem mais para tras");
    T(hist_step(&H,1,p)&&!strcmp(p,"/home/a"),"avancar"); hist_push(&H,"/home/a","/tmp"); T(!hist_step(&H,1,p),"navegar descarta avancar"); T(hist_step(&H,-1,p)&&!strcmp(p,"/home/a"),"volta apos descarte");
    memset(&H,0,sizeof H); char b[96]; for(int i=0;i<20;i++){ b[0]='/';b[1]='a'+i;b[2]=0; hist_push(&H,"/",b); } T(H.n==HN,"limite do historico"); int c=0; while(hist_step(&H,-1,p))c++; T(c==HN-1,"voltou ate o mais antigo guardado"); }
  /* Rnemo: migalhas, grade, rolagem, tipo */
  { int s[24],e[24],pl[24]; T(fm_split("/",s,e,pl,24)==1&&pl[0]==1,"split raiz"); int n=fm_split("/home/live/Documents",s,e,pl,24);
    T(n==4&&pl[1]==5&&pl[2]==10&&pl[3]==20&&e[3]-s[3]==9,"split 3 niveis"); T(fm_split("/a//b/",s,e,pl,24)==3,"split ignora barras duplas/final"); T(fm_split("/a/b/c/d",s,e,pl,3)==3,"split respeita cap"); }
  T(fm_cols(700-170)>=5&&fm_cols(10)==1&&fm_cols(8+FM_CW)==1&&fm_cols(8+2*FM_CW)==2,"colunas da grade");
  T(fm_clamp(7,20,4,2)==4&&fm_clamp(100,20,4,2)==12&&fm_clamp(-3,20,4,2)==0&&fm_clamp(5,3,4,2)==0,"clamp multiplo de colunas");
  T(fm_follow(0,9,4,2)==4&&fm_follow(8,2,4,2)==0&&fm_follow(4,5,4,2)==4&&fm_follow(4,-1,4,2)==4,"follow mostra a selecao");
  T(fm_cellidx(0,4,10,2,4+FM_CW+1,4+1,FM_CW,FM_CH)==1&&fm_cellidx(0,4,10,2,4,4+FM_CH,FM_CW,FM_CH)==4&&fm_cellidx(0,4,10,2,4+4*FM_CW,4,FM_CW,FM_CH)==-1
   &&fm_cellidx(0,4,6,2,4+3*FM_CW,4+FM_CH,FM_CW,FM_CH)==-1&&fm_cellidx(0,4,10,2,2,2,FM_CW,FM_CH)==-1&&fm_cellidx(4,4,10,2,4,4,FM_CW,FM_CH)==4,"cellidx grade");
  T(fm_cellidx(2,1,10,5,50,4+22*3+3,300,22)==5&&fm_cellidx(2,1,10,5,50,4+22*5,300,22)==-1,"cellidx lista");
  { char o[12]; fm_kind(1,"x",o); T(!strcmp(o,"Pasta"),"tipo pasta"); fm_kind(0,"a.gba",o); T(!strcmp(o,"GBA"),"tipo ext"); fm_kind(0,".bashrc",o); T(!strcmp(o,"Arquivo"),"tipo sem ext"); }
  printf(fails?"%d falhas\n":"fmlogic: tudo ok\n",fails); return fails!=0; }
