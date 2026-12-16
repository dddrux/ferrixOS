// gcc -Wall -o /tmp/quadro_test tests/quadro_test.c && /tmp/quadro_test
#include <assert.h>
#include <stdio.h>
#include "../userland/quadro.h"
int main(void){
  unsigned a[4*10]={0},b[4*10]={0}; int y0,y1;
  assert(!quadro_muda(a,b,4,10,&y0,&y1));
  b[3*4+1]=7; b[6*4]=9; assert(quadro_muda(a,b,4,10,&y0,&y1)&&y0==3&&y1==7&&a[3*4+1]==7);
  assert(!quadro_muda(a,b,4,10,&y0,&y1));
  for(int dh=1;dh<=700;dh+=13)for(int s=0;s<160;s+=7){ int d0,d1; quadro_faixa(s,s+1,160,dh,&d0,&d1);
    for(int d=0;d<dh;d++)assert((d*160/dh==s)==(d>=d0&&d<d1)); }
  puts("quadro: ok"); return 0; }
