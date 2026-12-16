/* F3D para programas em C do Ferrix (P14): libf3d.a. Tudo em ponto fixo 16.16 (65536 = 1.0); angulo: 65536 = volta inteira.
   Matrizes: int m[16], linha a linha (m[4*l+c]), vetor coluna. Cores XRGB 0xRRGGBB. */
#ifndef F3D_H
#define F3D_H
typedef struct { unsigned clear; int fog; unsigned fog_color; int fog_start, fog_end; int cull, load, tile; } f3d_opts; /* tile 0 = 64; fog: 0/1 (inicio/fim = w) */
struct f3d_vtx { int x, y, z, u, v; unsigned char r, g, b; };            /* u,v: 65536 = textura inteira (repete) */
struct f3d_obj { int mvp[16]; const struct f3d_vtx *v; int nv; const unsigned short *idx; int ni; int tex; }; /* tex < 0: sem textura */
int  f3d_init(void);                                      /* 0 ok; chamado sozinho se esquecido */
int  f3d_tex_new(int w, int h, const unsigned *px);       /* lados potencia de 2 (ate 1024); devolve indice ou -1 */
int  f3d_tex_update(int tex, const unsigned *px);         /* troca os texels (video); 0 ok */
void f3d_tex_free(int tex);
/* cena por objetos: ordena, descarta o que esta fora e desenha por blocos em dst (pitch em pixels). Devolve triangulos desenhados. */
int  f3d_render(unsigned *dst, int w, int h, int pitch, const struct f3d_obj *o, int n, const f3d_opts *op);
/* triangulos avulsos ja em espaco de recorte (backend do TinyGL): cv[27] = 3 x {x y z w u v r g b}, 0 <= z <= w */
void f3d_begin(int w, int h, const f3d_opts *op);
void f3d_tri(const int *cv, int tex);
int  f3d_end(unsigned *dst, int pitch);
void f3d_mat_ident(int *m);
void f3d_mat_persp(int *m, int focal, int aspect, int near, int far);
void f3d_mat_trans(int *m, int x, int y, int z);
void f3d_mat_scale(int *m, int x, int y, int z);
void f3d_mat_rot(int *m, int eixo, int ang);              /* eixo 0 = x, 1 = y, 2 = z */
void f3d_mat_mul(int *out, const int *a, const int *b);   /* out = a depois b (aplica a primeiro, como Mat4::then) */
int  f3d_sin(int ang);
int  f3d_cos(int ang);
#endif
