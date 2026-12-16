#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef unsigned char u8; typedef unsigned int u32;
static void*im_alloc(u32 n){return calloc(1,n?n:1);} static void im_free(void*p,u32 n){(void)n;free(p);}
#include "../../userland/img.h"
int main(int c,char**v){ FILE*f=fopen(v[1],"rb"); if(!f)return 3; fseek(f,0,SEEK_END); long n=ftell(f); fseek(f,0,SEEK_SET); u8*b=malloc(n); fread(b,1,n,f); fclose(f);
  im_t o; int r=im_decode(b,n,&o); if(r){ fprintf(stderr,"ERR %s\n",im_er); free(b); return 1; }
  FILE*g=fopen(v[2],"wb"); fprintf(g,"%d %d\n",o.w,o.h); for(int i=0;i<o.w*o.h;i++){ u32 p=o.px[i]; u8 q[4]={(p>>16)&255,(p>>8)&255,p&255,p>>24}; fwrite(q,1,4,g);} fclose(g); free(o.px); free(b); return 0; }
