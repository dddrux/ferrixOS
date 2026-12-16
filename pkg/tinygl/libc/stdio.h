#ifndef FX_STDIO_H
#define FX_STDIO_H
#include <stdarg.h>
typedef struct { int fd; } FILE;
extern FILE *stdout, *stderr;
int fprintf(FILE *f, const char *fmt, ...); int vfprintf(FILE *f, const char *fmt, va_list ap); int printf(const char *fmt, ...);
#endif
