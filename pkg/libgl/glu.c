/* GLU mínimo (o que a maioria dos programas GL 1.1 usa). x87 inline via libc/math.h. */
#include <math.h>
#include <GL/glu.h>
void gluPerspective(double fovy, double aspect, double zn, double zf) {
  double t = zn * tan(fovy * M_PI / 360.0), r = t * aspect; glFrustum(-r, r, -t, t, zn, zf);
}
void gluOrtho2D(double l, double r, double b, double t) {   /* TinyGL não tem glOrtho: monta a matriz (z -1..1) */
  GLfloat m[16] = {2 / (r - l), 0, 0, 0, 0, 2 / (t - b), 0, 0, 0, 0, -1, 0, -(r + l) / (r - l), -(t + b) / (t - b), 0, 1};
  glMultMatrixf(m);
}
void gluLookAt(double ex, double ey, double ez, double cx, double cy, double cz, double ux, double uy, double uz) {
  double f[3] = {cx - ex, cy - ey, cz - ez}, n = sqrt(f[0]*f[0] + f[1]*f[1] + f[2]*f[2]); if (n == 0) return;
  f[0] /= n; f[1] /= n; f[2] /= n;
  double s[3] = {f[1]*uz - f[2]*uy, f[2]*ux - f[0]*uz, f[0]*uy - f[1]*ux}; n = sqrt(s[0]*s[0] + s[1]*s[1] + s[2]*s[2]); if (n == 0) return;
  s[0] /= n; s[1] /= n; s[2] /= n;
  double u[3] = {s[1]*f[2] - s[2]*f[1], s[2]*f[0] - s[0]*f[2], s[0]*f[1] - s[1]*f[0]};
  GLfloat m[16] = {s[0], u[0], -f[0], 0, s[1], u[1], -f[1], 0, s[2], u[2], -f[2], 0, 0, 0, 0, 1};
  glMultMatrixf(m); glTranslatef(-ex, -ey, -ez);
}
