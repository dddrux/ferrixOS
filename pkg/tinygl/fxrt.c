/* Mini runtime do pacote tinygl para o Ferrix: syscalls Linux i386 (int 0x80), malloc (brk), mem*, printf minimo, _start. */
#include <stddef.h>
#include <stdarg.h>
#include <string.h>
#include <stdlib.h>
#include <stdio.h>
long fx_sys(long n, long a, long b, long c) { long r; __asm__ volatile("int $0x80" : "=a"(r) : "0"(n), "b"(a), "c"(b), "d"(c) : "memory"); return r; }

void *memcpy(void *d, const void *s, size_t n) { void *r = d; __asm__ volatile("rep movsb" : "+D"(d), "+S"(s), "+c"(n) : : "memory"); return r; }
void *memset(void *d, int c, size_t n) { void *r = d; __asm__ volatile("rep stosb" : "+D"(d), "+c"(n) : "a"(c) : "memory"); return r; }
void *memmove(void *d, const void *s, size_t n) { unsigned char *a = d; const unsigned char *b = s;
  if (a < b || a >= b + n) while (n--) *a++ = *b++; else { a += n; b += n; while (n--) *--a = *--b; } return d; }
int memcmp(const void *x, const void *y, size_t n) { const unsigned char *a = x, *b = y; for (; n; n--, a++, b++) if (*a != *b) return *a - *b; return 0; }
size_t strlen(const char *s) { size_t n = 0; while (s[n]) n++; return n; }
int strcmp(const char *a, const char *b) { while (*a && *a == *b) { a++; b++; } return (unsigned char)*a - (unsigned char)*b; }

/* malloc: lista livre ordenada por endereco (first-fit, divide e junta vizinhos) sobre brk. Cabecalho de 16 bytes. */
typedef struct blk { size_t sz; struct blk *next; size_t pad[2]; } blk;
static blk *freel;
void *malloc(size_t n) {
  n = (n + 15) & ~(size_t)15; if (!n) n = 16;
  for (blk **p = &freel; *p; p = &(*p)->next) if ((*p)->sz >= n) { blk *b = *p;
    if (b->sz >= n + sizeof(blk) + 16) { blk *r = (blk *)((char *)(b + 1) + n); r->sz = b->sz - n - sizeof(blk); r->next = b->next; b->sz = n; *p = r; } else *p = b->next;
    return b + 1; }
  long cur = fx_sys(45, 0, 0, 0); cur = (cur + 15) & ~15L;
  long end = cur + (long)sizeof(blk) + (long)n;
  if (fx_sys(45, end, 0, 0) < end) return 0;
  blk *b = (blk *)cur; b->sz = n; return b + 1; }
void free(void *p) { if (!p) return; blk *b = (blk *)p - 1, *prev = 0, *c = freel;
  while (c && c < b) { prev = c; c = c->next; }
  b->next = c; if (prev) prev->next = b; else freel = b;
  if (c && (char *)(b + 1) + b->sz == (char *)c) { b->sz += sizeof(blk) + c->sz; b->next = c->next; }
  if (prev && (char *)(prev + 1) + prev->sz == (char *)b) { prev->sz += sizeof(blk) + b->sz; prev->next = b->next; } }
void *calloc(size_t a, size_t b) { size_t n = a * b; if (a && n / a != b) return 0; void *p = malloc(n); if (p) memset(p, 0, n); return p; }
void *realloc(void *p, size_t n) { if (!p) return malloc(n); blk *b = (blk *)p - 1; if (b->sz >= n) return p;
  void *q = malloc(n); if (q) { memcpy(q, p, b->sz); free(p); } return q; }
void exit(int c) { fx_sys(1, c, 0, 0); for (;;); }
void abort(void) { exit(134); }

static FILE o = {1}, e = {2}; FILE *stdout = &o, *stderr = &e;
static void put(int fd, const char *s, size_t n) { fx_sys(4, fd, (long)s, n); }
int vfprintf(FILE *f, const char *fm, va_list ap) { /* %s %d %u %x %c %% (com l/z ignorados) */
  char b[16]; int tot = 0;
  for (; *fm; fm++) {
    if (*fm != '%') { put(f->fd, fm, 1); tot++; continue; }
    fm++; int pr = 6; while (*fm == 'l' || *fm == 'z' || (*fm >= '0' && *fm <= '9') || *fm == '.') { if (*fm == '.') { pr = 0; while (fm[1] >= '0' && fm[1] <= '9') pr = pr * 10 + *++fm - '0'; } fm++; }
    if (*fm == 's') { const char *s = va_arg(ap, const char *); if (!s) s = "(null)"; put(f->fd, s, strlen(s)); tot += strlen(s); }
    else if (*fm == 'c') { char c = va_arg(ap, int); put(f->fd, &c, 1); tot++; }
    else if (*fm == 'd' || *fm == 'u' || *fm == 'x') { unsigned v; int n = 0; unsigned base = *fm == 'x' ? 16 : 10;
      if (*fm == 'd') { int s = va_arg(ap, int); if (s < 0) { put(f->fd, "-", 1); tot++; v = -(unsigned)s; } else v = s; } else v = va_arg(ap, unsigned);
      do { b[n++] = "0123456789abcdef"[v % base]; v /= base; } while (v);
      while (n) { put(f->fd, &b[--n], 1); tot++; } }
    else if (*fm == '%') { put(f->fd, "%", 1); tot++; }
    else if (*fm == 'f' || *fm == 'g' || *fm == 'e') { double d = va_arg(ap, double); if (pr > 9) pr = 9;
      if (d != d) { put(f->fd, "nan", 3); tot += 3; continue; }
      if (d < 0) { put(f->fd, "-", 1); tot++; d = -d; }
      if (d > 1.8e19) { put(f->fd, "inf", 3); tot += 3; continue; }
      double rd = 0.5; for (int i = 0; i < pr; i++) rd /= 10; d += rd;
      unsigned long long ip = (unsigned long long)d; double fr = d - (double)ip; int n = 0;
      do { b[n++] = '0' + ip % 10; ip /= 10; } while (ip && n < 16); while (n) { put(f->fd, &b[--n], 1); tot++; }
      if (pr) { put(f->fd, ".", 1); tot++; for (int i = 0; i < pr; i++) { fr *= 10; int dg = (int)fr; fr -= dg; char c = '0' + dg; put(f->fd, &c, 1); tot++; } } } }
  return tot; }
int fprintf(FILE *f, const char *fm, ...) { va_list ap; va_start(ap, fm); int r = vfprintf(f, fm, ap); va_end(ap); return r; }
int printf(const char *fm, ...) { va_list ap; va_start(ap, fm); int r = vfprintf(stdout, fm, ap); va_end(ap); return r; }

/* Ponto de entrada (so quando o programa nao define o proprio _start): inicializa a FPU e chama main(). */
extern int main(int, char **);
void fx_start_c(long *sp) { __asm__ volatile("fninit"); exit(main((int)sp[0], (char **)(sp + 1))); }
__asm__(".globl _start\n_start:\n xor %ebp,%ebp\n mov %esp,%eax\n and $-16,%esp\n push %eax\n call fx_start_c\n");
