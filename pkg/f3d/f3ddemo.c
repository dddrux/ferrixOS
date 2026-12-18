/* Demos do F3D (P14): f3ddemo [-w] [-2] [-s N] cubo | corredor | gba ROM.gba
   sem -w: tela cheia em /dev/fb0 (ate 1920x1200, resolucao nativa, 2 paginas com troca sem tearing quando o kernel oferece), Esc sai e mostra os fps. -2: metade da resolucao, ampliada 2x.
   -w: janela do rx (240x160 em /tmp/gba.fb, teclas em /tmp/gba.keys). -s N: sai sozinho apos N segundos. */
#include "f3d.h"
typedef unsigned u32;
static int sc(int n, int a, int b, int c) { int r; __asm__ volatile("int $0x80" : "=a"(r) : "0"(n), "b"(a), "c"(b), "d"(c) : "memory"); return r; }
static int sc6(int n, int a, int b, int c, int d, int e) { int r;
	__asm__ volatile("push %%ebp; xor %%ebp,%%ebp; int $0x80; pop %%ebp" : "=a"(r) : "0"(n), "b"(a), "c"(b), "d"(c), "S"(d), "D"(e) : "memory"); return r; }
#define P(x) ((int)(x))
/* palavras de 4 bytes (rep movsl/stosl): o renderer (Rust) chama estes dois a cada bloco e no fill do z-buffer (0xFFFF vira memset); byte a byte era o gargalo */
void *memcpy(void *d, const void *s, unsigned n) { void *r = d; unsigned q = n >> 2; __asm__ volatile("rep movsl" : "+D"(d), "+S"(s), "+c"(q) :: "memory"); q = n & 3; __asm__ volatile("rep movsb" : "+D"(d), "+S"(s), "+c"(q) :: "memory"); return r; }
void *memset(void *d, int c, unsigned n) { void *r = d; unsigned q = n >> 2, v = (c & 255) * 0x01010101u; __asm__ volatile("rep stosl" : "+D"(d), "+c"(q) : "a"(v) : "memory"); q = n & 3; __asm__ volatile("rep stosb" : "+D"(d), "+c"(q) : "a"(v) : "memory"); return r; }
static void cp4(u32 *d, const u32 *s, unsigned n) { __asm__ volatile("rep movsl" : "+D"(d), "+S"(s), "+c"(n) :: "memory"); }
static void say(const char *s) { int n = 0; while (s[n]) n++; sc(4, 1, P(s), n); }
static void num(u32 v) { char b[12]; int i = 11; b[i] = 0; do b[--i] = '0' + v % 10; while (v /= 10); say(b + i); }
static void die(const char *s) { say(s); sc(1, 1, 0, 0); }
static int eq(const char *a, const char *b) { while (*a && *a == *b) a++, b++; return *a == *b; }
static u32 ms(void) { u32 t[2] = {0, 0}; sc(265, 0, P(t), 0); return t[0] * 1000u + t[1] / 1000000u; }
#define ONE 65536
static u32 ln[1920], img[1920 * 1200], tex[256 * 256], gbafb[240 * 160], tgba[256 * 256];

static void checker(u32 *p, int n, u32 a, u32 b) { for (int y = 0; y < n; y++) for (int x = 0; x < n; x++) p[y * n + x] = ((x >> 3) ^ (y >> 3)) & 1 ? a : b; }
static struct f3d_vtx cv[24]; static unsigned short ci[36]; static struct f3d_obj cube;
static void cube_init(void) {
	static const signed char c[8][3] = {{-1,-1,-1},{1,-1,-1},{1,1,-1},{-1,1,-1},{-1,-1,1},{1,-1,1},{1,1,1},{-1,1,1}};
	static const char f[6][4] = {{0,1,2,3},{5,4,7,6},{1,5,6,2},{4,0,3,7},{3,2,6,7},{4,5,1,0}};
	static const u32 cor[6] = {0xFF8080, 0x80FF80, 0x80A0FF, 0xFFFF80, 0xFF80FF, 0x80FFFF};
	for (int i = 0; i < 6; i++) for (int k = 0; k < 4; k++) {
		struct f3d_vtx *v = &cv[i * 4 + k];
		v->x = c[(int)f[i][k]][0] * ONE; v->y = c[(int)f[i][k]][1] * ONE; v->z = c[(int)f[i][k]][2] * ONE;
		v->u = (k == 1 || k == 2) * 2 * ONE; v->v = (k >= 2) * 2 * ONE;
		v->r = cor[i] >> 16; v->g = cor[i] >> 8; v->b = cor[i];
	}
	for (int i = 0; i < 6; i++) { unsigned short *q = &ci[i * 6]; int b = i * 4; q[0] = b; q[1] = b + 1; q[2] = b + 2; q[3] = b; q[4] = b + 2; q[5] = b + 3; }
	cube.v = cv; cube.nv = 24; cube.idx = ci; cube.ni = 36;
}
/* corredor: 4 paredes, 40 unidades de comprimento, textura repete a cada 2 */
static struct f3d_vtx hv[16 * 20]; static unsigned short hi[16 * 20 / 4 * 6]; static struct f3d_obj hall;
static void hall_init(void) {
	int n = 0, m = 0;
	for (int s = 0; s < 20; s++) for (int w = 0; w < 4; w++) {
		static const signed char a[4][2] = {{-1,-1},{1,-1},{1,1},{-1,1}};
		int x0 = a[w][0], y0 = a[w][1], x1 = a[(w + 1) & 3][0], y1 = a[(w + 1) & 3][1], z0 = s * 2, z1 = s * 2 + 2;
		int g = w & 1 ? 200 : 255;
		int px[4] = {x0, x1, x1, x0}, py[4] = {y0, y1, y1, y0}, pz[4] = {z0, z0, z1, z1};
		for (int k = 0; k < 4; k++) { struct f3d_vtx *v = &hv[n + k]; v->x = px[k] * ONE; v->y = py[k] * ONE; v->z = pz[k] * ONE;
			v->u = (k == 1 || k == 2) * 2 * ONE; v->v = (k >= 2) * 2 * ONE; v->r = v->g = v->b = g; }
		hi[m++] = n; hi[m++] = n + 1; hi[m++] = n + 2; hi[m++] = n; hi[m++] = n + 2; hi[m++] = n + 3; n += 4;
	}
	hall.v = hv; hall.nv = n; hall.idx = hi; hall.ni = m;
}
static struct f3d_vtx qv[4]; static unsigned short qi[6] = {0, 1, 2, 0, 2, 3}; static struct f3d_obj quad;
static void quad_init(void) {
	for (int k = 0; k < 4; k++) { struct f3d_vtx *v = &qv[k]; int x = (k == 1 || k == 2) ? 1 : -1, y = k >= 2 ? -1 : 1;
		v->x = x * 3 * ONE / 2 * 1; v->y = y * ONE; v->z = 0; v->u = (x > 0) * (240 * ONE / 256); v->v = (y < 0) * (160 * ONE / 256); v->r = v->g = v->b = 255; }
	quad.v = qv; quad.nv = 4; quad.idx = qi; quad.ni = 6;
}
static unsigned short keybit(int c) { switch (c) { case 44: return 1; case 45: return 2; case 14: return 4; case 28: return 8; case 106: return 16; case 105: return 32; case 103: return 64; case 108: return 128; } return 0; }

__asm__(".globl _start\n_start: mov %esp,%eax; lea 4(%eax),%ecx; push %ecx; push (%eax); call main; mov %eax,%ebx; mov $1,%eax; int $0x80");
int main(int argc, char **argv) {
	int win = 0, half = 0, secs = 0, ai = 1;
	for (; ai < argc && argv[ai][0] == '-'; ai++) { if (eq(argv[ai], "-w")) win = 1; else if (eq(argv[ai], "-2")) half = 1; else if (eq(argv[ai], "-s") && ai + 1 < argc) { for (const char *p = argv[++ai]; *p; p++) secs = secs * 10 + *p - '0'; } }
	if (ai >= argc) die("uso: f3ddemo [-w] [-2] [-s N] cubo | corredor | gba ROM.gba\n");
	int mode = eq(argv[ai], "cubo") ? 0 : eq(argv[ai], "corredor") ? 1 : eq(argv[ai], "gba") ? 2 : -1;
	if (mode < 0) die("f3ddemo: demo desconhecido (cubo, corredor, gba)\n");
	if (f3d_init() < 0) die("f3ddemo: sem memoria\n");
	int W = 800, H = 480, pitch = 0, ffd = -1, ev = -1, ofd = -1, kfd = -1, FW = 800, FH = 480, fon = 0, fpg = 0, VH = 0; unsigned char *fb = 0;
	if (win) { W = 240; H = 160; ofd = sc(5, P("/tmp/gba.fb"), 1, 0); kfd = sc(5, P("/tmp/gba.keys"), 0, 0); if (ofd < 0 || kfd < 0) die("f3ddemo: sem os arquivos da janela\n"); }
	else {
		u32 v[40], f[17];
		ffd = sc(5, P("/dev/fb0"), 2, 0);
		if (ffd < 0 || sc(54, ffd, 0x4600, P(v)) < 0 || sc(54, ffd, 0x4602, P(f)) < 0 || v[6] != 32) die("f3ddemo: sem /dev/fb0 de 32 bpp\n");
		FW = v[0] < 1920 ? v[0] : 1920; FH = v[1] < 1200 ? v[1] : 1200; pitch = f[11]; VH = v[1];
		fon = sc(54, ffd, 0x4621, 0) >= 0;   /* 2 paginas (QEMU/Bochs): desenha na escondida e troca */
		int m = sc6(192, 0, pitch * v[1] * (fon ? 2 : 1), 3, 1, ffd); if (m < 0 && m > -4096) die("f3ddemo: mmap do fb falhou\n");
		fb = (unsigned char *)m + (v[1] - FH) / 2 * pitch + (v[0] - FW) / 2 * 4;
		memset((void *)m, 0, pitch * v[1] * (fon ? 2 : 1));
		W = half ? FW / 2 : FW; H = half ? FH / 2 : FH;
		ev = sc(5, P("/dev/input/event0"), 0x800, 0);
	}
	int ctex = -1, gtex = -1, gfd = -1, gkfd = -1; unsigned short gkeys = 0;
	checker(tex, 64, 0xFFFFFF, 0x606080);
	ctex = f3d_tex_new(64, 64, tex);
	if (mode == 2) {
		if (win || ai + 1 >= argc) die("f3ddemo: gba precisa de ROM e roda em tela cheia\n");
		gfd = sc(5, P("/tmp/gba.fb"), 0x242, 0644); gkfd = sc(5, P("/tmp/gba.keys"), 0x242, 0644);
		sc(4, gkfd, P(&gkeys), 2);
		static char *av[] = {"gba", "-w", 0, 0}, *ev2[] = {0}; av[2] = argv[ai + 1];
		if (sc(2, 0, 0, 0) == 0) { sc(11, P("/home/live/gba"), P(av), P(ev2)); sc(11, P("/bin/gba"), P(av), P(ev2)); sc(1, 127, 0, 0); }
		gtex = f3d_tex_new(256, 256, tgba);
	}
	cube_init(); hall_init(); quad_init();
	f3d_opts op = {0x101828, 0, 0, 0, 0, 0, 0, 0};
	if (mode == 1) { op.fog = 1; op.fog_color = 0x101828; op.fog_start = 2 * ONE; op.fog_end = 24 * ONE; op.clear = 0x101828; }
	int hasfog = mode == 1;
	u32 t0 = ms(), frames = 0, ang = 0; int quit = 0;
	int persp[16], a[16], b[16], c[16];
	f3d_mat_persp(persp, 3 * ONE / 2, W * ONE / H, ONE / 4, 60 * ONE);
	while (!quit) {
		u32 now = ms();
		if (secs && now - t0 >= secs * 1000u) break;
		if (win) { u32 k = 0; sc(19, kfd, 0, 0); sc(3, kfd, P(&k), 2); if (k & 0x8000) break; }
		else if (ev >= 0) { struct { u32 t[2]; unsigned short type, code; int val; } e;
			while (sc(3, ev, P(&e), 16) == 16) { if (e.type != 1) continue; if (e.code == 1 && e.val == 1) quit = 1;
				if (mode == 2) { if (e.val) gkeys |= keybit(e.code); else gkeys &= ~keybit(e.code); } } }
		if (mode == 2) { sc(19, gkfd, 0, 0); sc(4, gkfd, P(&gkeys), 2); sc(19, gfd, 0, 0);
			if (sc(3, gfd, P(gbafb), sizeof gbafb) == sizeof gbafb) { for (int y = 0; y < 160; y++) for (int x = 0; x < 240; x++) tgba[y * 256 + x] = gbafb[y * 240 + x]; f3d_tex_update(gtex, tgba); } }
		ang += 300;
		f3d_opts o = op;
		if (mode == 0) {
			f3d_mat_rot(a, 1, ang); f3d_mat_rot(b, 0, ang * 2 / 3); f3d_mat_mul(c, a, b);
			f3d_mat_trans(a, 0, 0, 4 * ONE); f3d_mat_mul(b, c, a); f3d_mat_mul(cube.mvp, b, persp); cube.tex = ctex;
			f3d_render(img, W, H, W, &cube, 1, &o);
		} else if (mode == 1) {
			u32 z = (now - t0) * 3 % 2000u; /* 3 unidades por segundo, laco de 2 unidades */
			f3d_mat_trans(a, 0, 0, -(int)(z * ONE / 1000)); f3d_mat_rot(b, 2, f3d_sin(ang) / 8); f3d_mat_mul(c, a, b);
			f3d_mat_mul(hall.mvp, c, persp); hall.tex = ctex; f3d_render(img, W, H, W, &hall, 1, &o);
		} else {
			f3d_mat_rot(a, 1, f3d_sin(ang) / 6); f3d_mat_trans(b, 0, 0, 3 * ONE); f3d_mat_mul(c, a, b);
			f3d_mat_mul(quad.mvp, c, persp); quad.tex = gtex; f3d_render(img, W, H, W, &quad, 1, &o);
		}
		(void)hasfog;
		if (win) { sc(19, ofd, 0, 0); sc(4, ofd, P(img), 240 * 160 * 4); }
		else { int bk = fon ? 1 - fpg : 0; unsigned char *dst = fb + bk * VH * pitch;
			for (int y = 0; y < FH; y++) { u32 *d = (u32 *)(dst + y * pitch);
				if (!half) cp4(d, img + y * W, FW);
				else { if (!(y & 1)) { const u32 *s = img + (y >> 1) * W; for (int x = 0; x < FW; x++) ln[x] = s[x >> 1]; } cp4(d, ln, FW); } }   /* ampliacao 2x: monta a linha 1x e copia 2x (nunca le a VRAM) */
			if (fon) { sc(54, ffd, 0x4621, bk); fpg = bk; } }
		frames++; sc(158, 0, 0, 0);
	}
	if (mode == 2) { gkeys = 0x8000; sc(19, gkfd, 0, 0); sc(4, gkfd, P(&gkeys), 2); }
	u32 el = ms() - t0; if (!el) el = 1;
	u32 f10 = frames * 10000u / el;
	say("f3ddemo: "); num(f10 / 10); say(","); num(f10 % 10); say(" fps em "); num(W); say("x"); num(H); say("\n");
	return 0;
}
