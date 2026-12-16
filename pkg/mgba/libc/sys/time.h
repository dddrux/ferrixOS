#ifndef MA_STIME_H
#define MA_STIME_H
struct timeval { long tv_sec; long tv_usec; };
int gettimeofday(struct timeval*, void*);
#endif
