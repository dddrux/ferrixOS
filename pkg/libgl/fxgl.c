/* fxgl: contexto OpenGL do Ferrix sobre TinyGL. Só syscalls Linux i386 (int 0x80), sem libc do host. */
#include <stdlib.h>
#include <string.h>
#include <GL/fxgl.h>
#include "zbuffer.h"
extern long fx_sys(long, long, long, long);

static ZBuffer *zb; static int W, H, w, h, pitch, k = 1, off_x, off_y, offscreen;
static unsigned *fb, *abgr, *xrgb, *rowbuf; static long kbfd = -1;

static long mmap2(long len, long fd) { long r, a[6] = {0, len, 3, 1, fd, 0}; __asm__ volatile("int $0x80" : "=a"(r) : "0"(90), "b"(a) : "memory"); return r; }
static long ioc(long fd, long req, void *p) { return fx_sys(54, fd, req, (long)p); }

int fxglOpen(int cw, int ch, int flags) {
  w = cw; h = ch; offscreen = (flags & FXGL_OFFSCREEN) != 0; W = w; H = h; pitch = w * 4; k = 1;
  if (!offscreen) {
    unsigned char v[160], f[80]; long fd = fx_sys(5, (long)"/dev/fb0", 2, 0);
    if (fd < 0 || ioc(fd, 0x4600, v) < 0 || ioc(fd, 0x4602, f) < 0) return -1;
    if (*(int *)(v + 24) != 32) return -1;
    W = *(int *)(v + 0); H = *(int *)(v + 4); pitch = *(int *)(f + 44);
    long m = mmap2((long)pitch * H, fd); if (m < 0 && m > -4096) return -2;
    fb = (unsigned *)m;
    k = W / w < H / h ? W / w : H / h; if (k < 1) k = 1;
    off_x = (W - w * k) / 2; off_y = (H - h * k) / 2;
    memset(fb, 0, (size_t)pitch * H);
    rowbuf = (unsigned *)malloc((size_t)w * k * 4); if (!rowbuf) return -3;
  }
  zb = ZB_open(w, h, ZB_MODE_RGBA, 0); abgr = (unsigned *)malloc((size_t)w * h * 4); xrgb = (unsigned *)malloc((size_t)w * h * 4);
  if (!zb || !abgr || !xrgb) return -3;
  glInit(zb); glViewport(0, 0, w, h); glEnable(GL_DEPTH_TEST); glClearColor(0, 0, 0, 1);
  if (flags & FXGL_KEYS) kbfd = fx_sys(5, (long)"/dev/input/event0", 0x800 /* O_NONBLOCK */, 0);
  return 0;
}

void fxglClose(void) { if (zb) { glClose(); ZB_close(zb); zb = 0; } if (kbfd >= 0) { fx_sys(6, kbfd, 0, 0); kbfd = -1; } }
int fxglWidth(void) { return w; } int fxglHeight(void) { return h; }
const unsigned *fxglFrame(void) { return xrgb; }

void fxglSwapBuffers(void) {
  if (!zb) return;
  ZB_copyFrameBuffer(zb, abgr, w * (int)sizeof(unsigned));
  for (int i = 0; i < w * h; i++) xrgb[i] = abgr[i] | 0xFF000000;   /* TGL_FEATURE_RENDER_BITS=32: o TinyGL já entrega 0x00RRGGBB */
  if (offscreen) return;
  for (int y = 0; y < h; y++) {   /* amplia a linha 1x em RAM e grava sequencial no fb (write-combining) */
    const unsigned *s = xrgb + y * w; unsigned *d = rowbuf;
    if (k == 1) d = (unsigned *)s; else for (int x = 0; x < w; x++) for (int j = 0; j < k; j++) *d++ = s[x];
    d = k == 1 ? (unsigned *)s : rowbuf;
    for (int r = 0; r < k; r++) memcpy((char *)fb + (long)(off_y + y * k + r) * pitch + off_x * 4, d, (size_t)w * k * 4);
  }
}

int fxglKeys(unsigned char keys[256]) {
  unsigned char b[16 * 32]; int n = 0; if (kbfd < 0) return 0;
  for (;;) { long r = fx_sys(3, kbfd, (long)b, sizeof b); if (r < 16) break;
    for (long o = 0; o + 16 <= r; o += 16) { unsigned short ty = *(unsigned short *)(b + o + 8), c = *(unsigned short *)(b + o + 10); int val = *(int *)(b + o + 12);
      if (ty == 1 && c < 256 && val != 2) { keys[c] = val != 0; n++; } } }
  return n;
}

double fxglTime(void) { long long t[2] = {0, 0}; fx_sys(403, 1, (long)t, 0); return (double)t[0] + (double)t[1] * 1e-9; }
void fxglSleepMs(int ms) { long t[2] = {ms / 1000, (ms % 1000) * 1000000L}; fx_sys(162, (long)t, 0, 0); }
