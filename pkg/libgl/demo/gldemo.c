/* gldemo: cubo texturizado com luz, em tela cheia (ESC sai). Uso: gldemo [largura altura] — padrão 320x192 (ampliado). Mostra fps ao sair. */
#include <stdio.h>
#include <string.h>
#include <math.h>
#include <GL/glu.h>
#include <GL/fxgl.h>
static int atoi_(const char *s) { int n = 0; while (*s >= '0' && *s <= '9') n = n * 10 + *s++ - '0'; return n; }
int main(int argc, char **argv) {
  int w = argc > 2 ? atoi_(argv[1]) : 320, h = argc > 2 ? atoi_(argv[2]) : 192;
  int e = fxglOpen(w, h, FXGL_KEYS); if (e) { printf("gldemo: fxglOpen falhou (%d)\n", e); return 1; }
  static unsigned char tex[32 * 32 * 3]; for (int y = 0; y < 32; y++) for (int x = 0; x < 32; x++) { int c = ((x >> 3) ^ (y >> 3)) & 1; unsigned char *p = tex + (y * 32 + x) * 3; p[0] = c ? 230 : 60; p[1] = c ? 200 : 90; p[2] = c ? 60 : 200; }
  GLuint id; glGenTextures(1, &id); glBindTexture(GL_TEXTURE_2D, id);
  glTexImage2D(GL_TEXTURE_2D, 0, 3, 32, 32, 0, GL_RGB, GL_UNSIGNED_BYTE, tex);
  glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
  glEnable(GL_TEXTURE_2D); glEnable(GL_LIGHTING); glEnable(GL_LIGHT0); glEnable(GL_COLOR_MATERIAL); glEnable(GL_CULL_FACE);
  GLfloat lp[4] = {2, 3, 4, 1}; glLightfv(GL_LIGHT0, GL_POSITION, lp);
  glClearColor(0.05f, 0.08f, 0.15f, 1);
  glMatrixMode(GL_PROJECTION); glLoadIdentity(); gluPerspective(60, (double)w / h, 1, 20); glMatrixMode(GL_MODELVIEW);
  static const float N[6][3] = {{0,0,1},{0,0,-1},{1,0,0},{-1,0,0},{0,1,0},{0,-1,0}};
  unsigned char keys[256]; memset(keys, 0, sizeof keys);
  double t0 = fxglTime(); int frames = 0;
  while (!keys[1]) {
    double t = fxglTime() - t0; fxglKeys(keys);
    glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT); glLoadIdentity(); gluLookAt(0, 1.5, 5, 0, 0, 0, 0, 1, 0);
    glRotatef((float)(t * 40), 0, 1, 0); glRotatef((float)(t * 25), 1, 0, 0);
    glColor3f(1, 1, 1); glBegin(GL_QUADS);
    for (int s = 0; s < 6; s++) { glNormal3f(N[s][0], N[s][1], N[s][2]); int ax = s / 2;
      for (int q = 0; q < 4; q++) { float u = (q == 0 || q == 3) ? -1.f : 1.f, v = (q < 2) ? -1.f : 1.f, p[3];
        p[ax] = (s & 1) ? -1.f : 1.f; p[(ax + 1) % 3] = u; p[(ax + 2) % 3] = v;
        glTexCoord2f(u * .5f + .5f, v * .5f + .5f); glVertex3f(p[0], p[1], p[2]); } }
    glEnd(); fxglSwapBuffers(); frames++;
  }
  double dt = fxglTime() - t0; fxglClose(); printf("gldemo: %d quadros em %d ms (%d fps)\n", frames, (int)(dt * 1000), (int)(frames / dt)); return 0;
}
