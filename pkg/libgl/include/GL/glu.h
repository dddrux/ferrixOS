#ifndef FERRIX_GLU_H
#define FERRIX_GLU_H
#include <GL/gl.h>
void gluPerspective(double fovy, double aspect, double znear, double zfar);
void gluLookAt(double ex, double ey, double ez, double cx, double cy, double cz, double ux, double uy, double uz);
void gluOrtho2D(double l, double r, double b, double t);
#endif
