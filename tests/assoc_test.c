// gcc -o /tmp/assoc_test tests/assoc_test.c && /tmp/assoc_test   (testa pkg/arquivos/src/assoc.h no PC)
#include <stdio.h>
#include <string.h>
static int slen(const char*s){int n=0;while(s[n])n++;return n;}
static int seq(const char*a,const char*b){while(*a&&*a==*b){a++;b++;}return *a==*b;}
static void scpy(char*d,const char*s,int max){int i=0;for(;i<max-1&&s[i];i++)d[i]=s[i];d[i]=0;}
#include "../pkg/arquivos/src/assoc.h"
static int fails; static void T(int c,const char*m){ if(!c){printf("FALHOU: %s\n",m);fails++;} }
int main(void){ char e[8]; int c[8];
  ac_ext("Foto.JPG",e); T(!strcmp(e,"jpg"),"ext minuscula"); ac_ext("a.tar.gz",e); T(!strcmp(e,"gz"),"ultima ext");
  ac_ext("Makefile",e); T(!e[0],"sem ext"); ac_ext(".bashrc",e); T(!e[0],"oculto sem ext"); ac_ext("x.muitolonga",e); T(!e[0],"ext longa"); ac_ext("x.a b",e); T(!e[0],"ext invalida");
  T(ac_res("gba")==AP_GBA,"gba padrao"); T(ac_res("txt")==AP_NOTAS,"txt padrao"); T(ac_res("ppm")==AP_WALL,"ppm padrao"); T(ac_res("")==AP_NOTAS,"sem ext = notas"); T(ac_res("zzz")==AP_NOTAS,"desconhecida = notas");
  int n=ac_cand("gba",c); T(n==2&&c[0]==AP_GBA&&c[1]==AP_NOTAS,"cand gba"); n=ac_cand("txt",c); T(n==1&&c[0]==AP_NOTAS,"cand txt"); n=ac_cand("ppm",c); T(n==2&&c[0]==AP_WALL&&c[1]==AP_NOTAS,"cand ppm"); n=ac_cand("png",c); T(n==1&&c[0]==AP_NOTAS,"cand png");
  const char*s="# sistema\ntxt=notas\nGBA = gba\n  md=gba  \nbad\n=notas\nx=naoexiste\nlonglongx=gba\nA B=gba\n"; ac_parse(&ac_sys,s,strlen(s));
  T(ac_sys.n==2,"sistema: so linhas validas (txt, md); 'GBA = gba' tem espacos no meio e e rejeitada"); T(ac_res("md")==AP_GBA,"sistema md=gba");
  const char*u="md=notas\r\nppm=notas\n"; ac_parse(&ac_usr,u,strlen(u)); T(ac_res("md")==AP_NOTAS,"usuario vence sistema"); T(ac_res("ppm")==AP_NOTAS,"usuario ppm"); n=ac_cand("ppm",c); T(n==2&&c[0]==AP_NOTAS&&c[1]==AP_WALL,"cand ppm com usuario");
  ac_put(&ac_usr,"gba",AP_NOTAS); ac_put(&ac_usr,"gba",AP_GBA); T(ac_usr.n==3,"put sobrescreve sem duplicar");
  char o[256]; int l=ac_ser(o,256); AcT tmp; ac_parse(&tmp,o,l); T(tmp.n==3&&tmp.t[0].a==AP_NOTAS,"serializa/lê de volta"); l=ac_ser(o,40); T(l<40,"respeita o limite");
  for(int i=0;i<40;i++){ char x[8]; x[0]='a'+i%26; x[1]='a'+i/26; x[2]=0; ac_put(&ac_usr,x,AP_GBA); } T(ac_usr.n==AC_MAX,"tabela cheia nao estoura");
  printf(fails?"%d falha(s)\n":"ok\n",fails); return fails!=0; }
