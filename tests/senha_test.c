// gcc -Wall -o /tmp/st tests/senha_test.c && /tmp/st
#include <assert.h>
#include <string.h>
#include <stdio.h>
#include "../pkg/openbox/src/senha.h"
int main(void){ char c[128]; sn_open("casa");
  for(int i=0;i<7;i++)assert(sn_key(30,'a')==1);
  assert(sn_key(28,0)==0); assert(sn_key(30,'b')==1); assert(sn_key(30,'x')==1); assert(sn_key(14,0)==1);
  assert(sn_key(28,0)==2); sn_cmd(c); assert(!strcmp(c,"connect\tcasa\taaaaaaab\n"));
  assert(sn_key(1,0)==3); sn_close(); assert(!sn.on&&!sn.pw[0]);
  sn_open("x"); for(int i=0;i<80;i++)sn_key(30,'a'); assert(sn.n==63); puts("ok"); return 0; }
