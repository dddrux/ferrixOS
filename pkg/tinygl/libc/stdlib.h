#ifndef FX_STDLIB_H
#define FX_STDLIB_H
#include <stddef.h>
void *malloc(size_t n); void *calloc(size_t a, size_t b); void *realloc(void *p, size_t n); void free(void *p);
void exit(int c) __attribute__((noreturn)); void abort(void) __attribute__((noreturn));
static inline int abs(int x) { return x < 0 ? -x : x; }
#define NULL ((void *)0)
#endif
