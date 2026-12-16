// Lógica pura da troca de resolução (usada pelo rx e testada no PC: tests/modo_test.c).
#ifndef MODO_H
#define MODO_H
#define MODO_PRAZO 15000 /* ms para confirmar o modo novo */
static void modo_encaixa(int*x,int*y,int*w,int*h,int W_,int H_){ if(*w>W_)*w=W_; if(*h>H_)*h=H_; if(*x+*w>W_)*x=W_-*w; if(*y+*h>H_)*y=H_-*h; if(*x<0)*x=0; if(*y<0)*y=0; }
typedef struct{int on,w,h;long fim;}Modo; /* w,h = modo anterior */
static void modo_pede(Modo*m,int w,int h,long t){ if(!m->on){m->w=w;m->h=h;} m->on=1; m->fim=t+MODO_PRAZO; }
static int modo_resta(const Modo*m,long t){ long r=m->fim-t; return r>0?(int)((r+999)/1000):0; }
static int modo_venceu(const Modo*m,long t){ return m->on&&t-m->fim>=0; }
#endif
