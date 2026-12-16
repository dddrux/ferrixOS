/* libc.c - libc minima freestanding para o motor GBA (mGBA) do MiniAtom */
#include <stdint.h>
#include <stddef.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <time.h>
#include <sys/time.h>
#include <math.h>
#include "ma_sys.h"

int errno;
struct MA_FILE { int fd; };
static struct MA_FILE f_out = {1}, f_err = {2};
FILE* stdout = &f_out;
FILE* stderr = &f_err;

/* ---------- memoria / strings ---------- */
void* memcpy(void* d, const void* s, size_t n) {
	void* r = d;
	/* rep movsl: bem mais rapido que movsb no C7 e na VRAM; cauda em bytes */
	size_t q = n >> 2; n &= 3;
	__asm__ volatile("rep movsl" : "+D"(d), "+S"(s), "+c"(q) : : "memory");
	__asm__ volatile("rep movsb" : "+D"(d), "+S"(s), "+c"(n) : : "memory");
	return r;
}
void* memmove(void* d, const void* s, size_t n) {
	if ((uintptr_t) d <= (uintptr_t) s || (uintptr_t) d >= (uintptr_t) s + n) return memcpy(d, s, n);
	uint8_t* dd = (uint8_t*) d + n; const uint8_t* ss = (const uint8_t*) s + n;
	while (n--) *--dd = *--ss;
	return d;
}
void* memset(void* d, int c, size_t n) {
	void* r = d;
	size_t q = n >> 2; n &= 3; uint32_t w = (uint8_t) c * 0x01010101u;
	__asm__ volatile("rep stosl" : "+D"(d), "+c"(q) : "a"(w) : "memory");
	__asm__ volatile("rep stosb" : "+D"(d), "+c"(n) : "a"(c) : "memory");
	return r;
}
int memcmp(const void* a, const void* b, size_t n) {
	const uint8_t* x = a; const uint8_t* y = b;
	for (; n >= 4 && *(const uint32_t*) x == *(const uint32_t*) y; n -= 4) { x += 4; y += 4; }
	for (; n; n--, x++, y++) if (*x != *y) return *x - *y;
	return 0;
}
void* memchr(const void* s, int c, size_t n) {
	const uint8_t* p = s;
	for (; n; n--, p++) if (*p == (uint8_t) c) return (void*) p;
	return NULL;
}
size_t strlen(const char* s) { size_t n = 0; while (s[n]) n++; return n; }
size_t strnlen(const char* s, size_t m) { size_t n = 0; while (n < m && s[n]) n++; return n; }
int strcmp(const char* a, const char* b) {
	while (*a && *a == *b) { a++; b++; }
	return (uint8_t) *a - (uint8_t) *b;
}
int strncmp(const char* a, const char* b, size_t n) {
	for (; n; n--, a++, b++) {
		if (*a != *b) return (uint8_t) *a - (uint8_t) *b;
		if (!*a) return 0;
	}
	return 0;
}
static int lc(int c) { return (c >= 'A' && c <= 'Z') ? c + 32 : c; }
int strcasecmp(const char* a, const char* b) {
	while (*a && lc(*a) == lc(*b)) { a++; b++; }
	return lc((uint8_t) *a) - lc((uint8_t) *b);
}
int strncasecmp(const char* a, const char* b, size_t n) {
	for (; n; n--, a++, b++) {
		if (lc(*a) != lc(*b)) return lc((uint8_t) *a) - lc((uint8_t) *b);
		if (!*a) return 0;
	}
	return 0;
}
char* strcpy(char* d, const char* s) { char* r = d; while ((*d++ = *s++)); return r; }
char* strncpy(char* d, const char* s, size_t n) {
	size_t i = 0;
	for (; i < n && s[i]; i++) d[i] = s[i];
	for (; i < n; i++) d[i] = 0;
	return d;
}
char* strcat(char* d, const char* s) { strcpy(d + strlen(d), s); return d; }
char* strncat(char* d, const char* s, size_t n) {
	char* e = d + strlen(d);
	while (n-- && *s) *e++ = *s++;
	*e = 0;
	return d;
}
char* strchr(const char* s, int c) {
	for (;; s++) { if (*s == (char) c) return (char*) s; if (!*s) return NULL; }
}
char* strrchr(const char* s, int c) {
	const char* r = NULL;
	for (;; s++) { if (*s == (char) c) r = s; if (!*s) return (char*) r; }
}
char* strstr(const char* h, const char* n) {
	size_t l = strlen(n);
	if (!l) return (char*) h;
	for (; *h; h++) if (!strncmp(h, n, l)) return (char*) h;
	return NULL;
}

/* ---------- malloc (lista livre por endereco, com fusao) ---------- */
struct blk { size_t size; struct blk* next; };   /* size inclui o cabecalho; livre se estiver na lista */
#define HDR 16
static struct blk* freelist;
static int heap_ready;
static void heap_init(void) {
	void* b; size_t s;
	ma_heap_area(&b, &s);
	uintptr_t a = ((uintptr_t) b + 15) & ~(uintptr_t) 15;
	s -= a - (uintptr_t) b;
	freelist = (struct blk*) a;
	freelist->size = s & ~(size_t) 15;
	freelist->next = NULL;
	heap_ready = 1;
}
void* malloc(size_t n) {
	if (!heap_ready) heap_init();
	if (!n) n = 1;
	size_t need = ((n + 15) & ~(size_t) 15) + HDR;
	struct blk** pp = &freelist;
	for (struct blk* b = freelist; b; pp = &b->next, b = b->next) {
		if (b->size < need) continue;
		if (b->size >= need + HDR + 16) {
			struct blk* r = (struct blk*) ((uint8_t*) b + need);
			r->size = b->size - need; r->next = b->next;
			b->size = need; *pp = r;
		} else {
			*pp = b->next;
		}
		return (uint8_t*) b + HDR;
	}
	return NULL;
}
void free(void* p) {
	if (!p) return;
	struct blk* b = (struct blk*) ((uint8_t*) p - HDR);
	struct blk* prev = NULL; struct blk* c = freelist;
	while (c && c < b) { prev = c; c = c->next; }
	b->next = c;
	if (prev) prev->next = b; else freelist = b;
	if (c && (uint8_t*) b + b->size == (uint8_t*) c) { b->size += c->size; b->next = c->next; }
	if (prev && (uint8_t*) prev + prev->size == (uint8_t*) b) { prev->size += b->size; prev->next = b->next; }
}
void* calloc(size_t a, size_t b) {
	size_t n = a * b;
	if (b && n / b != a) return NULL;
	void* p = malloc(n);
	if (p) memset(p, 0, n);
	return p;
}
void* realloc(void* p, size_t n) {
	if (!p) return malloc(n);
	if (!n) { free(p); return NULL; }
	struct blk* b = (struct blk*) ((uint8_t*) p - HDR);
	size_t old = b->size - HDR;
	if (n <= old) return p;
	void* q = malloc(n);
	if (!q) return NULL;
	memcpy(q, p, old);
	free(p);
	return q;
}

/* ---------- inteiros 64 bits (sem libgcc) ---------- */
static uint64_t udivmod64(uint64_t n, uint64_t d, uint64_t* rem) {
	uint64_t q = 0, r = 0;
	if (!d) { if (rem) *rem = 0; return 0; }
	for (int i = 63; i >= 0; i--) {
		r = (r << 1) | ((n >> i) & 1);
		if (r >= d) { r -= d; q |= (uint64_t) 1 << i; }
	}
	if (rem) *rem = r;
	return q;
}
uint64_t __udivdi3(uint64_t a, uint64_t b) { return udivmod64(a, b, NULL); }
uint64_t __umoddi3(uint64_t a, uint64_t b) { uint64_t r; udivmod64(a, b, &r); return r; }
int64_t __divdi3(int64_t a, int64_t b) {
	int neg = (a < 0) ^ (b < 0);
	uint64_t q = udivmod64(a < 0 ? -(uint64_t) a : a, b < 0 ? -(uint64_t) b : b, NULL);
	return neg ? -(int64_t) q : (int64_t) q;
}
int64_t __moddi3(int64_t a, int64_t b) {
	uint64_t r; udivmod64(a < 0 ? -(uint64_t) a : a, b < 0 ? -(uint64_t) b : b, &r);
	return a < 0 ? -(int64_t) r : (int64_t) r;
}

/* ---------- stdlib ---------- */
int abs(int x) { return x < 0 ? -x : x; }
long labs(long x) { return x < 0 ? -x : x; }
div_t div(int a, int b) { div_t d; d.quot = a / b; d.rem = a % b; return d; }
static unsigned rnd = 1;
int rand(void) { rnd = rnd * 1103515245u + 12345u; return (rnd >> 16) & 0x7FFF; }
void srand(unsigned s) { rnd = s; }
char* getenv(const char* n) { (void) n; return NULL; }
void exit(int c) { ma_exit(c); }
void abort(void) { ma_puts("abort\n", 6); ma_exit(134); }
int atoi(const char* s) { return (int) strtol(s, NULL, 10); }
static int dig(int c) {
	if (c >= '0' && c <= '9') return c - '0';
	if (c >= 'a' && c <= 'z') return c - 'a' + 10;
	if (c >= 'A' && c <= 'Z') return c - 'A' + 10;
	return 99;
}
unsigned long strtoul(const char* s, char** e, int base) {
	while (*s == ' ' || (*s >= 9 && *s <= 13)) s++;
	int neg = 0;
	if (*s == '-') { neg = 1; s++; } else if (*s == '+') s++;
	if ((base == 0 || base == 16) && s[0] == '0' && (s[1] == 'x' || s[1] == 'X')) { s += 2; base = 16; }
	else if (base == 0) base = (s[0] == '0') ? 8 : 10;
	unsigned long v = 0;
	while (dig(*s) < base) v = v * base + dig(*s++);
	if (e) *e = (char*) s;
	return neg ? -v : v;
}
long strtol(const char* s, char** e, int base) { return (long) strtoul(s, e, base); }
float strtof(const char* s, char** e) {
	while (*s == ' ') s++;
	int neg = 0;
	if (*s == '-') { neg = 1; s++; } else if (*s == '+') s++;
	double v = 0, f = 0.1;
	while (*s >= '0' && *s <= '9') v = v * 10 + (*s++ - '0');
	if (*s == '.') { s++; while (*s >= '0' && *s <= '9') { v += (*s++ - '0') * f; f /= 10; } }
	if (e) *e = (char*) s;
	return (float) (neg ? -v : v);
}
void qsort(void* base, size_t n, size_t sz, int (*cmp)(const void*, const void*)) {
	uint8_t* a = base; uint8_t tmp[64];
	if (sz > sizeof(tmp)) return;
	for (size_t i = 1; i < n; i++) {
		memcpy(tmp, a + i * sz, sz);
		size_t j = i;
		while (j > 0 && cmp(a + (j - 1) * sz, tmp) > 0) { memcpy(a + j * sz, a + (j - 1) * sz, sz); j--; }
		memcpy(a + j * sz, tmp, sz);
	}
}

/* ---------- math (x87) ---------- */
double floor(double x) {
	if (x >= 4503599627370496.0 || x <= -4503599627370496.0) return x;
	long long i = (long long) x;
	return (double) ((double) i > x ? i - 1 : i);
}
double ceil(double x) { return -floor(-x); }
double fabs(double x) { return x < 0 ? -x : x; }
float floorf(float x) { return (float) floor(x); }
float ceilf(float x) { return (float) ceil(x); }
float fabsf(float x) { return x < 0 ? -x : x; }
double round(double x) { return floor(x + 0.5); }
float roundf(float x) { return (float) round(x); }
double sqrt(double x) { double r; __asm__("fsqrt" : "=t"(r) : "0"(x)); return r; }
float sqrtf(float x) { return (float) sqrt(x); }
double sin(double x) { double r; __asm__("fsin" : "=t"(r) : "0"(x)); return r; }
double cos(double x) { double r; __asm__("fcos" : "=t"(r) : "0"(x)); return r; }
float sinf(float x) { return (float) sin(x); }
float cosf(float x) { return (float) cos(x); }
double fmod(double a, double b) { double r; __asm__("1: fprem; fnstsw %%ax; testb $4,%%ah; jnz 1b" : "=t"(r) : "0"(a), "u"(b) : "ax", "cc"); return r; }
float fminf(float a, float b) { return a < b ? a : b; }
float fmaxf(float a, float b) { return a > b ? a : b; }
double exp2(double x) {
	double fl = floor(x), fr = x - fl, r;
	__asm__("f2xm1" : "=t"(r) : "0"(fr));
	r += 1.0;
	double sc = fl;
	__asm__("fscale" : "+t"(r) : "u"(sc));
	return r;
}
float exp2f(float x) { return (float) exp2(x); }
double pow(double a, double b) {
	if (b == 0) return 1;
	if (a <= 0) { if (a == 0) return 0; long long k = (long long) b; if ((double) k != b) return 0; double p = pow(-a, b); return (k & 1) ? -p : p; }
	double l;
	__asm__("fyl2x" : "=t"(l) : "0"(a), "u"(b) : "st(1)");
	return exp2(l);
}

/* ---------- printf ---------- */
static void put_num(char** o, char* end, uint64_t v, int base, int upper, int neg, int width, int prec, int left, int zero, int plus) {
	char buf[24]; int n = 0;
	const char* dg = upper ? "0123456789ABCDEF" : "0123456789abcdef";
	if (v == 0) buf[n++] = '0';
	while (v) { uint64_t r; v = udivmod64(v, base, &r); buf[n++] = dg[r]; }
	int sign = neg || plus;
	int zeros = prec > n ? prec - n : 0;
	int len = n + zeros + sign;
	int pad = width > len ? width - len : 0;
	#define PUT(c) do { if (*o < end) **o = (c); (*o)++; } while (0)
	if (!left && !(zero && prec < 0)) while (pad--) PUT(' ');
	if (sign) PUT(neg ? '-' : '+');
	if (!left && zero && prec < 0) while (pad--) PUT('0');
	while (zeros--) PUT('0');
	while (n) PUT(buf[--n]);
	if (left) while (pad--) PUT(' ');
}
#define PUTL(c) do { if (o < end) *o = (c); o++; } while (0)
int vsnprintf(char* out, size_t size, const char* f, va_list ap) {
	char* o = out; char* end = out + (size ? size - 1 : 0);
	if (!size) end = out;
	for (; *f; f++) {
		if (*f != '%') { PUTL(*f); continue; }
		f++;
		int left = 0, zero = 0, plus = 0, width = 0, prec = -1, lng = 0;
		for (;; f++) { if (*f == '-') left = 1; else if (*f == '0') zero = 1; else if (*f == '+') plus = 1; else if (*f == ' ' || *f == '#') ; else break; }
		if (*f == '*') { width = va_arg(ap, int); if (width < 0) { left = 1; width = -width; } f++; }
		else while (*f >= '0' && *f <= '9') width = width * 10 + *f++ - '0';
		if (*f == '.') { f++; prec = 0; if (*f == '*') { prec = va_arg(ap, int); f++; } else while (*f >= '0' && *f <= '9') prec = prec * 10 + *f++ - '0'; }
		for (;; f++) { if (*f == 'l') lng++; else if (*f == 'h' || *f == 'z' || *f == 'j' || *f == 't') { if (*f != 'h') lng = 1; } else break; }
		switch (*f) {
		case 'd': case 'i': {
			int64_t v = lng >= 2 ? va_arg(ap, int64_t) : (int64_t) va_arg(ap, int);
			put_num(&o, end, v < 0 ? -(uint64_t) v : (uint64_t) v, 10, 0, v < 0, width, prec, left, zero, plus);
			break; }
		case 'u': case 'x': case 'X': case 'o': {
			uint64_t v = lng >= 2 ? va_arg(ap, uint64_t) : (uint64_t) va_arg(ap, unsigned);
			put_num(&o, end, v, *f == 'u' ? 10 : *f == 'o' ? 8 : 16, *f == 'X', 0, width, prec, left, zero, 0);
			break; }
		case 'p': put_num(&o, end, (uintptr_t) va_arg(ap, void*), 16, 0, 0, width, prec, left, zero, 0); break;
		case 'c': { int c = va_arg(ap, int); int pad = width > 1 ? width - 1 : 0; if (!left) while (pad--) PUTL(' '); PUTL(c); if (left) while (pad--) PUTL(' '); break; }
		case 's': {
			const char* s = va_arg(ap, const char*); if (!s) s = "(null)";
			int l = (int) (prec >= 0 ? strnlen(s, prec) : strlen(s)); int pad = width > l ? width - l : 0;
			if (!left) while (pad--) PUTL(' ');
			for (int i = 0; i < l; i++) PUTL(s[i]);
			if (left) while (pad--) PUTL(' ');
			break; }
		case 'f': case 'g': case 'e': {
			double d = va_arg(ap, double); int neg = d < 0; if (neg) d = -d;
			uint64_t ip = (uint64_t) d; uint64_t fp = (uint64_t) ((d - (double) ip) * 1000000.0);
			put_num(&o, end, ip, 10, 0, neg, 0, -1, 0, 0, 0); PUTL('.');
			put_num(&o, end, fp, 10, 0, 0, 6, -1, 0, 1, 0);
			break; }
		case '%': PUTL('%'); break;
		case 0: f--; break;
		default: PUTL('%'); PUTL(*f); break;
		}
	}
	if (size) *(o < end ? o : end) = 0;
	return (int) (o - out);
}
int snprintf(char* o, size_t n, const char* f, ...) { va_list ap; va_start(ap, f); int r = vsnprintf(o, n, f, ap); va_end(ap); return r; }
int sprintf(char* o, const char* f, ...) { va_list ap; va_start(ap, f); int r = vsnprintf(o, 0x7FFFFFFF, f, ap); va_end(ap); return r; }
static void emit(const char* f, va_list ap) {
	char b[256]; int n = vsnprintf(b, sizeof b, f, ap);
	if (n > 255) n = 255;
	ma_puts(b, n);
}
int printf(const char* f, ...) { va_list ap; va_start(ap, f); emit(f, ap); va_end(ap); return 0; }
int vprintf(const char* f, va_list ap) { emit(f, ap); return 0; }
int fprintf(FILE* fp, const char* f, ...) { (void) fp; va_list ap; va_start(ap, f); emit(f, ap); va_end(ap); return 0; }
int vfprintf(FILE* fp, const char* f, va_list ap) { (void) fp; emit(f, ap); return 0; }
int puts(const char* s) { ma_puts(s, (int) strlen(s)); ma_puts("\n", 1); return 0; }
int fputs(const char* s, FILE* fp) { (void) fp; ma_puts(s, (int) strlen(s)); return 0; }
int putchar(int c) { char ch = (char) c; ma_puts(&ch, 1); return c; }
char* fgets(char* s, int n, FILE* fp) { (void) s; (void) n; (void) fp; return NULL; }
FILE* fopen(const char* p, const char* m) { (void) p; (void) m; return NULL; }
int fclose(FILE* f) { (void) f; return 0; }
int sscanf(const char* s, const char* f, ...) { (void) s; (void) f; return 0; }

/* ---------- tempo / sistema ---------- */
time_t time(time_t* t) { time_t v = 1700000000 + (time_t) (ma_ticks() / 100); if (t) *t = v; return v; }
int gettimeofday(struct timeval* tv, void* tz) {
	(void) tz; uint32_t t = ma_ticks();
	tv->tv_sec = 1700000000 + t / 100; tv->tv_usec = (t % 100) * 10000;
	return 0;
}
time_t mktime(struct tm* tm) { (void) tm; return 1700000000; }
struct tm* localtime(const time_t* t) { static struct tm z; (void) t; return &z; }
size_t strftime(char* s, size_t n, const char* f, const struct tm* tm) { (void) f; (void) tm; if (n) s[0] = 0; return 0; }
char* getcwd(char* b, size_t n) { if (n > 1) { b[0] = '/'; b[1] = 0; } return b; }
int mkdir(const char* p, int m) { (void) p; (void) m; return -1; }
struct VFile;
struct VFile* VFileOpenFD(const char* path, int flags) { (void) path; (void) flags; return NULL; }
