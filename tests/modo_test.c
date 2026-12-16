// gcc -Wall -o /tmp/modo_test tests/modo_test.c && /tmp/modo_test
#include <assert.h>
#include <stdio.h>
#include "../userland/modo.h"
int main(void){
  int md[][2]={{1280,800},{1280,768},{1024,768},{800,600},{640,480}};
  int x=900,y=500,w=1280,h=772;
  for(int i=0;i<100;i++){ int W=md[i%5][0],H=md[i%5][1]-28; modo_encaixa(&x,&y,&w,&h,W,H); assert(x>=0&&y>=0&&x+w<=W&&y+h<=H); }
  Modo m={0}; modo_pede(&m,1280,768,1000); modo_pede(&m,800,600,2000);
  assert(m.w==1280&&m.h==768);           /* guarda o último modo confirmado */
  assert(!modo_venceu(&m,16999)&&modo_venceu(&m,17000)&&modo_resta(&m,2000)==15);
  puts("modo: ok"); return 0; }
