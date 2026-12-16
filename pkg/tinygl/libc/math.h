#ifndef FX_MATH_H
#define FX_MATH_H
/* x87 inline (i386 sem SSE). */
#define M_PI 3.14159265358979323846
static inline double sqrt(double x) { double r; __asm__("fsqrt" : "=t"(r) : "0"(x)); return r; }
static inline double sin(double x) { double r; __asm__("fsin" : "=t"(r) : "0"(x)); return r; }
static inline double cos(double x) { double r; __asm__("fcos" : "=t"(r) : "0"(x)); return r; }
static inline double tan(double x) { double r; __asm__("fptan; fstp %%st(0)" : "=t"(r) : "0"(x)); return r; }
static inline double atan2(double y, double x) { double r; __asm__("fpatan" : "=t"(r) : "0"(x), "u"(y) : "st(1)"); return r; }
static inline double fabs(double x) { double r; __asm__("fabs" : "=t"(r) : "0"(x)); return r; }
static inline double floor(double x) { unsigned short c, n; __asm__ volatile("fnstcw %0" : "=m"(c)); n = (c & 0xF3FF) | 0x0400; double r;
  __asm__ volatile("fldcw %2; frndint; fldcw %1" : "=t"(r) : "m"(c), "m"(n), "0"(x)); return r; }
static inline double ceil(double x) { unsigned short c, n; __asm__ volatile("fnstcw %0" : "=m"(c)); n = (c & 0xF3FF) | 0x0800; double r;
  __asm__ volatile("fldcw %2; frndint; fldcw %1" : "=t"(r) : "m"(c), "m"(n), "0"(x)); return r; }
static inline double pow(double b, double e) {
  if (b == 0.0) return e == 0.0 ? 1.0 : 0.0;
  int neg = 0; if (b < 0) { b = -b; double fe = floor(e); if (fe == e && ((long long)e & 1)) neg = 1; }
  double l, r, i, f; __asm__("fyl2x" : "=t"(l) : "0"(b), "u"(e) : "st(1)"); /* e*log2(b) */
  i = floor(l); f = l - i; __asm__("f2xm1" : "=t"(r) : "0"(f)); r += 1.0;
  __asm__("fscale" : "=t"(r) : "0"(r), "u"(i)); return neg ? -r : r; }
#define isfinite(x) (fabs(x) < __builtin_inf())
#endif
