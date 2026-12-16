/* Demo: cubo girando renderizado pelo TinyGL direto em /dev/fb0 (32 bpp). Rode do tty (o rx usa o mesmo framebuffer). */
#include <stdlib.h>
#include <string.h>
#include <TGL/gl.h>
#include "zbuffer.h"
extern long fx_sys(long, long, long, long);
static long mmap_fb(long len, long fd) { long r, a[6] = {0, len, 3, 1, fd, 0}; __asm__ volatile("int $0x80" : "=a"(r) : "0"(90), "b"(a) : "memory"); return r; }
int main(void) {
  unsigned char v[160], f[68]; long fd = fx_sys(5, (long)"/dev/fb0", 2, 0);
  if (fd < 0 || fx_sys(54, 0, 0, 0) == 12345) return 1;
  { long q[3] = {fd, 0x4600, (long)v}; long r; __asm__ volatile("int $0x80" : "=a"(r) : "0"(54), "b"(fd), "c"(0x4600L), "d"(v) : "memory"); if (r < 0) return 2;
    __asm__ volatile("int $0x80" : "=a"(r) : "0"(54), "b"(fd), "c"(0x4602L), "d"(f) : "memory"); if (r < 0) return 2; (void)q; }
  int W = *(int *)(v + 0), H = *(int *)(v + 4), pitch = *(int *)(f + 44);
  unsigned *fb = (unsigned *)mmap_fb((long)pitch * H, fd); if ((long)fb < 0 && (long)fb > -4096) return 3;
  int w = 320, h = 240; ZBuffer *zb = ZB_open(w, h, ZB_MODE_RGBA, 0); if (!zb) return 4;
  glInit(zb); glClearColor(0.05f, 0.1f, 0.2f, 1); glEnable(GL_DEPTH_TEST); glViewport(0, 0, w, h);
  glMatrixMode(GL_PROJECTION); glLoadIdentity(); glFrustum(-1, 1, -0.75, 0.75, 1, 20); glMatrixMode(GL_MODELVIEW);
  static const float C[6][3] = {{1,0,0},{0,1,0},{0,0,1},{1,1,0},{0,1,1},{1,0,1}};
  static const float N[6][3] = {{0,0,1},{0,0,-1},{1,0,0},{-1,0,0},{0,1,0},{0,-1,0}};
  static unsigned buf[320 * 240];
  for (int t = 0; t < 600; t++) {
    glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT); glLoadIdentity(); glTranslatef(0, 0, -5); glRotatef(t * 2.f, 1, 1, 0); glRotatef(t * 3.f, 0, 1, 0);
    glBegin(GL_QUADS);
    for (int s = 0; s < 6; s++) { glColor3f(C[s][0], C[s][1], C[s][2]); glNormal3f(N[s][0], N[s][1], N[s][2]);
      for (int k = 0; k < 4; k++) { float u = (k == 0 || k == 3) ? -1.f : 1.f, vv = (k < 2) ? -1.f : 1.f; float p[3];
        int ax = s / 2; p[ax] = (s & 1) ? -1.f : 1.f; p[(ax + 1) % 3] = u; p[(ax + 2) % 3] = vv; glVertex3f(p[0], p[1], p[2]); } }
    glEnd();
    ZB_copyFrameBuffer(zb, buf, w * sizeof(unsigned));
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) { unsigned p = buf[y * w + x]; /* ABGR -> XRGB */
      p = (p & 0xFF00FF00) | ((p & 0xFF) << 16) | ((p >> 16) & 0xFF); int X = (W - w * 2) / 2 + x * 2, Y = (H - h * 2) / 2 + y * 2;
      if (X >= 0 && Y >= 0 && X + 1 < W && Y + 1 < H) { unsigned *r0 = (unsigned *)((char *)fb + Y * pitch) + X, *r1 = (unsigned *)((char *)fb + (Y + 1) * pitch) + X; r0[0] = r0[1] = r1[0] = r1[1] = p; } }
    struct { long s, n; } ts = {0, 16000000}; fx_sys(162, (long)&ts, 0, 0);
  }
  glClose(); ZB_close(zb); return 0; }
