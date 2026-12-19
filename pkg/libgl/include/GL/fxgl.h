/* fxgl: contexto OpenGL do Ferrix (o "GLX/EGL" daqui). Janela = /dev/fb0 em tela cheia (ampliação inteira, centralizada)
   ou memória (FXGL_OFFSCREEN: testes, ou para o programa levar o quadro a uma janela do rx). Um programa x87 por vez. */
#ifndef FERRIX_FXGL_H
#define FERRIX_FXGL_H
#include <GL/gl.h>
#define FXGL_OFFSCREEN 1   /* não abre /dev/fb0: só renderiza em memória (fxglFrame) */
#define FXGL_KEYS      2   /* lê o teclado (/dev/input/event0) em fxglKeys */
/* Abre contexto w x h (cria o TinyGL, liga teste de profundidade e viewport). 0 = ok, <0 = erro (-1 fb, -2 mmap, -3 memória). */
int fxglOpen(int w, int h, int flags);
void fxglClose(void);
/* Termina o quadro: copia o buffer do GL (XRGB de 32 bits) para a tela, ampliado k vezes (k = maior inteiro que cabe). */
void fxglSwapBuffers(void);
/* Último quadro em XRGB (w*h, de cima p/ baixo); válido após fxglSwapBuffers. */
const unsigned *fxglFrame(void);
int fxglWidth(void); int fxglHeight(void);
/* Estado das teclas por código Linux (KEY_ESC = 1, KEY_W = 17...). Retorna nº de eventos lidos. Precisa de FXGL_KEYS. */
int fxglKeys(unsigned char keys[256]);
double fxglTime(void);          /* segundos desde um instante qualquer (relógio monotônico) */
void fxglSleepMs(int ms);
#endif
