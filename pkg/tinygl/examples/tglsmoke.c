/* Teste rapido: renderiza um triangulo e confere os pixels (nao precisa de framebuffer). Imprime OK/FALHA. */
#include <stdlib.h>
#include <stdio.h>
#include <TGL/gl.h>
#include "zbuffer.h"
int main(void) {
  enum { w = 64, h = 64 }; static unsigned buf[w * h]; ZBuffer *zb = ZB_open(w, h, ZB_MODE_RGBA, 0); if (!zb) { printf("FALHA open\n"); return 1; }
  glInit(zb); glClearColor(0, 0, 0, 1); glViewport(0, 0, w, h); glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
  glMatrixMode(GL_PROJECTION); glLoadIdentity(); glMatrixMode(GL_MODELVIEW); glLoadIdentity();
  glBegin(GL_TRIANGLES); glColor3f(1, 0, 0); glVertex3f(-.8f, -.8f, 0); glVertex3f(.8f, -.8f, 0); glVertex3f(0, .8f, 0); glEnd();
  ZB_copyFrameBuffer(zb, buf, w * sizeof(unsigned)); int n = 0; for (int i = 0; i < w * h; i++) if (buf[i] & 0xFFFFFF) n++;
  printf("pixels=%d centro=%x %s\n", n, buf[32 * w + 32] & 0xFFFFFF, n > 800 && n < 2000 ? "OK" : "FALHA");
  { void *a = malloc(100), *b = malloc(100), *c = malloc(100); free(a); free(b); void *d = malloc(200); printf("juncao=%s f=%.3f %f\n", d == a ? "OK" : "FALHA", 3.14159, -2.5); free(c); free(d); }
  glClose(); ZB_close(zb); return n > 800 && n < 2000 ? 0 : 1; }
