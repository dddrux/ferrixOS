// Lógica pura do quadro de jogo (usada pelo rx e testada no PC: tests/quadro_test.c).
#ifndef QUADRO_H
#define QUADRO_H
// Copia `novo` (w x h) sobre `velho` e devolve em [*y0,*y1) as linhas que mudaram; 0 = quadro igual.
static int quadro_muda(unsigned*velho,const unsigned*novo,int w,int h,int*y0,int*y1){ *y0=h; *y1=0;
  for(int y=0;y<h;y++){ unsigned*a=velho+y*w; const unsigned*b=novo+y*w; int x=0; while(x<w&&a[x]==b[x])x++; if(x==w)continue;
    for(;x<w;x++)a[x]=b[x]; if(y<*y0)*y0=y; *y1=y+1; }
  return *y1>*y0; }
// Linhas [y0,y1) da fonte (altura h) -> linhas [*d0,*d1) do destino (altura dh), no mapeamento sy=dy*h/dh.
static void quadro_faixa(int y0,int y1,int h,int dh,int*d0,int*d1){ *d0=(y0*dh+h-1)/h; *d1=(y1*dh+h-1)/h; }
#endif
