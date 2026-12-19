/* Teste offscreen: triângulo vermelho sobre fundo azul, com gluPerspective/gluLookAt; confere centro, canto e que a troca de buffers gera XRGB. */
#include <stdio.h>
#include <GL/glu.h>
#include <GL/fxgl.h>
int main(void) {
  if (fxglOpen(64, 48, FXGL_OFFSCREEN)) { printf("FALHA open\n"); return 1; }
  glClearColor(0, 0, 1, 1); glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
  glMatrixMode(GL_PROJECTION); glLoadIdentity(); gluPerspective(60, 64.0 / 48.0, 1, 10); glMatrixMode(GL_MODELVIEW); glLoadIdentity();
  gluLookAt(0, 0, 3, 0, 0, 0, 0, 1, 0);
  glColor3f(1, 0, 0); glBegin(GL_TRIANGLES); glVertex3f(-1, -1, 0); glVertex3f(1, -1, 0); glVertex3f(0, 1, 0); glEnd();
  fxglSwapBuffers(); const unsigned *f = fxglFrame();
  unsigned c = f[24 * 64 + 32] & 0xFFFFFF, k = f[0] & 0xFFFFFF; double t = fxglTime();
  printf("centro=%06x canto=%06x t>0=%d\n", c, k, t > 0);
  fxglClose(); int ok = (c >> 16) >= 0xF0 && (c & 0xFFFF) < 0x10 && (k & 255) >= 0xF0 && (k >> 8) < 0x10;   /* tolera arredondamento do TinyGL (0xFE) */
  return (ok && t > 0) ? 0 : 2;
}
