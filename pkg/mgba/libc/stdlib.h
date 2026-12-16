#ifndef MA_STDLIB_H
#define MA_STDLIB_H
#include <stddef.h>
#define NULL ((void*)0)
#define EXIT_FAILURE 1
#define EXIT_SUCCESS 0
#define RAND_MAX 32767
void* malloc(size_t); void* calloc(size_t,size_t); void* realloc(void*,size_t); void free(void*);
void exit(int) __attribute__((noreturn)); void abort(void) __attribute__((noreturn));
typedef struct { int quot, rem; } div_t;
div_t div(int,int);
int abs(int); long labs(long);
void qsort(void*,size_t,size_t,int(*)(const void*,const void*));
long strtol(const char*,char**,int); unsigned long strtoul(const char*,char**,int); int atoi(const char*);
int rand(void); void srand(unsigned);
char* getenv(const char*);
char* getcwd(char*, size_t);
float strtof(const char*,char**);
#endif
