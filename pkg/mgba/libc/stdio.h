#ifndef MA_STDIO_H
#define MA_STDIO_H
#include <stddef.h>
#include <stdarg.h>
typedef struct MA_FILE FILE;
typedef long off_t;
extern FILE* stdout; extern FILE* stderr;
#define EOF (-1)
#define SEEK_SET 0
#define SEEK_CUR 1
#define SEEK_END 2
int snprintf(char*,size_t,const char*,...); int vsnprintf(char*,size_t,const char*,va_list);
int sprintf(char*,const char*,...);
int printf(const char*,...); int fprintf(FILE*,const char*,...); int vfprintf(FILE*,const char*,va_list);
FILE* fopen(const char*,const char*); int fclose(FILE*);
char* fgets(char*,int,FILE*); int puts(const char*); int putchar(int); int fputs(const char*,FILE*);
int sscanf(const char*,const char*,...);
int vprintf(const char*,va_list);
#endif
