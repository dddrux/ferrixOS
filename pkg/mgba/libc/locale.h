#ifndef MA_LOCALE_H
#define MA_LOCALE_H
#define LC_ALL 6
#define LC_NUMERIC 1
static inline char* setlocale(int c,const char* l){(void)c;(void)l;return (char*)"C";}
#endif
