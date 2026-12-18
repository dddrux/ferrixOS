/* gba para o Ferrix: core mGBA freestanding. Uso: gba [-w] [-f] ROM.gba
/* -f: grava "emu=N render=M" (por segundo) em /tmp/gba.fps.
 * -w: janela do rx (quadros em memoria compartilhada, teclas em /tmp/gba.keys). Sem -w: tela cheia em /dev/fb0, Esc sai. */
#include "ma_sys.h"
#include <string.h>
#include <mgba/core/core.h>
#include <mgba/gba/core.h>
#include <mgba/internal/gba/gba.h>
#include <mgba-util/vfs.h>
#include <mgba-util/audio-buffer.h>
#include <mgba/core/log.h>

static int sc6(int n, int a, int b, int c, int d, int e) {
	int r;
	__asm__ volatile("push %%ebp; xor %%ebp,%%ebp; int $0x80; pop %%ebp"
		: "=a"(r) : "0"(n), "b"(a), "c"(b), "d"(c), "S"(d), "D"(e) : "memory");
	return r;
}
#define sc(n, a, b, c) sc6(n, (int) (a), (int) (b), (int) (c), 0, 0)
void ma_exit(int code) { sc(1, code, 0, 0); for (;;) ; }
void ma_puts(const char* s, int n) { sc(4, 1, s, n); }
static uint32_t us(void) { uint32_t t[2] = {0, 0}; sc(265, 0, t, 0); return t[0] * 1000000u + t[1] / 1000u; } /* so os 32 bits baixos: compare sempre por diferenca com sinal */
static uint32_t ms(void) { uint32_t t[2] = {0, 0}; sc(265, 0, t, 0); return t[0] * 1000u + t[1] / 1000000u; }
uint32_t ma_ticks(void) { return ms() / 10; }
static void msleep(uint32_t v) { uint32_t t[2] = {0, v * 1000000u}; sc(162, t, 0, 0); }
void ma_sleep_until(uint32_t t) { while ((int32_t) (ma_ticks() - t) < 0) msleep(5); }
#define HEAP (12u << 20)
void ma_heap_area(void** b, size_t* s) {
	uint32_t p = sc(45, 0, 0, 0);
	if ((uint32_t) sc(45, p + HEAP, 0, 0) != p + HEAP) { ma_puts("gba: sem memoria\n", 17); ma_exit(1); }
	*b = (void*) p; *s = HEAP;
}
static uint32_t bar[240 * 160];
/* q04 (janela): quadros em memoria compartilhada com o rx (chave 0x6742): [0]=contador, 16 bytes de cabecalho, 2 quadros 240x160 de 32 bpp.
 * Escreve no quadro que o rx NAO esta lendo, publica o contador e manda 1 byte pelo fd 15 (socket do rx) para acordar o rx. */
static volatile uint32_t* shm;
static uint32_t* shm_slot(void) { return (uint32_t*) shm + 4 + ((shm[0] + 1) & 1) * 240 * 160; }
static void shm_pub(void) { __asm__ volatile("" ::: "memory"); shm[0]++; char c = 1; sc(4, 15, &c, 1); }
/* progresso da leitura: texto no console (tela cheia) ou barra na janela */
static void progresso(int win, int pct) {
	if (!win) { char t[] = "\rCarregando o jogo...   0%"; int i = sizeof t - 3, v = pct; do { t[i--] = '0' + v % 10; v /= 10; } while (v); ma_puts(t, sizeof t - 1); return; }
	if (!shm) return;
	for (int y = 74; y < 86; y++) for (int x = 20; x < 220; x++)
		bar[y * 240 + x] = (x - 20) < pct * 2 ? 0x3d8bfd : 0x303030;
	memcpy(shm_slot(), bar, sizeof bar); shm_pub();
}
static void die(const char* m) { ma_puts(m, strlen(m)); ma_exit(1); }

static uint16_t vbuf[240 * 160], prev[240 * 160];
static uint32_t rgb[65536], line[240 * 8];
static void nolog(struct mLogger* l, int c, enum mLogLevel v, const char* f, va_list a) { (void) l; (void) c; (void) v; (void) f; (void) a; }
static struct mLogger quiet = { nolog, NULL };

static int keybit(int code) {
	switch (code) {
	case 44: return 1; case 45: return 2; case 14: return 4; case 28: return 8;
	case 106: return 16; case 105: return 32; case 103: return 64; case 108: return 128;
	case 31: return 256; case 30: return 512; }
	return 0;
}

/* som: mGBA (32768 Hz ou mais) -> /dev/dsp (48 kHz estereo), interpolacao linear em 16.16 */
static void som(struct mCore* core, int fd) {
	static int16_t in[2 * 2048], o[2 * 4096], ant[2];
	static uint32_t fase;
	struct mAudioBuffer* b = core->getAudioBuffer(core);
	int n = mAudioBufferRead(b, in, 2048);
	mAudioBufferClear(b);
	if (fd < 0 || n <= 0) return;
	uint32_t passo = (core->audioSampleRate(core) << 11) / 48000 << 5, fim = (uint32_t) n << 16;
	int m = 0;
	for (; fase < fim && m < 4096; fase += passo, m++) {
		int i = fase >> 16, f = (fase >> 1) & 0x7fff;
		for (int c = 0; c < 2; c++) { int a = i ? in[(i - 1) * 2 + c] : ant[c]; o[m * 2 + c] = a + (((in[i * 2 + c] - a) * f) >> 15); }
	}
	fase = fase >= fim ? fase - fim : 0;
	ant[0] = in[(n - 1) * 2]; ant[1] = in[(n - 1) * 2 + 1];
	sc(4, fd, o, m * 4);
}

int ferrix_main(int* sp) {
	int argc = sp[0]; char** argv = (char**) (sp + 1);
	int win = 0, fpsf = 0, ai = 1;
	for (; ai < argc && argv[ai][0] == '-'; ai++) { if (!strcmp(argv[ai], "-w")) win = 1; else if (!strcmp(argv[ai], "-f")) fpsf = 1; }
	if (argc <= ai) die("uso: gba [-w] [-f] ROM.gba\n");
	int fd = sc(5, argv[ai], 0, 0);
	if (fd < 0) die("gba: nao abriu a ROM\n");
	int size = sc(19, fd, 0, 2);
	sc(19, fd, 0, 0);
	if (size < 192 || size > (32 << 20)) die("gba: tamanho de ROM invalido\n");
	/* de preferencia mapeia: o kernel le do pendrive so o que o jogo tocar. Sem suporte (kernel antigo): le tudo. */
	int map = sc6(192, 0, size, 3, 2, fd);
	int lazy = !(map < 0 && map > -4096);
	uint8_t* rom = (uint8_t*) map;
	if (!lazy) {
		uint32_t base = sc(45, 0, 0, 0);
		if ((uint32_t) sc(45, base + size, 0, 0) != base + size) die("gba: sem memoria para a ROM\n");
		rom = (uint8_t*) base;
	}
	int last = -1;
	if (win) { int m = sc6(192, 0, 16 + 2 * 240 * 160 * 4, 3, 0x21, 0x6742); if (m < 0 && m > -4096) die("gba: sem memoria compartilhada\n"); shm = (volatile uint32_t*) m; }
	for (int got = lazy ? size : 0; got < size; ) {
		int pct = (got >> 10) * 100 / ((size >> 10) + 1);
		if (pct != last) progresso(win, last = pct);
		/* 8 KiB = uma chamada de BIOS: o kernel mascara teclado e mouse durante cada uma */
		int want = size - got > 8192 ? 8192 : size - got;
		int n = sc(3, fd, rom + got, want);
		if (n <= 0) die("gba: erro lendo a ROM\n");
		got += n;
		sc(158, 0, 0, 0);
	}
	sc(6, fd, 0, 0);
	if (!win) ma_puts("\n", 1);

	mLogSetDefaultLogger(&quiet);
	struct mCore* core = GBACoreCreate();
	if (!core) die("gba: falha ao criar o mGBA\n");
	mCoreInitConfig(core, NULL);
	if (!core->init(core)) die("gba: falha ao iniciar o mGBA\n");
	core->opts.skipBios = true;
	core->setVideoBuffer(core, (mColor*) vbuf, 240);
	core->setAudioBufferSize(core, 4608);
	struct VFile* vf = VFileFromMemory(rom, size);
	if (!vf || !core->loadROM(core, vf)) die("gba: ROM nao reconhecida\n");
	core->loadSave(core, VFileMemChunk(NULL, 0));
	core->reset(core);
	struct GBA* gba = core->board;
	gba->idleOptimization = IDLE_LOOP_DETECT;
	for (uint32_t c = 0; c < 65536; c++) {
		uint32_t r = c >> 11, g = (c >> 5) & 63, b = c & 31;
		rgb[c] = ((r << 3 | r >> 2) << 16) | ((g << 2 | g >> 4) << 8) | (b << 3 | b >> 2);
	}

	int kfd = -1, ev = -1, pitch = 0, s = 1;
	uint8_t* fb = NULL;
	if (win) {
		kfd = sc(5, "/tmp/gba.keys", 0, 0);
		if (kfd < 0) die("gba: sem o arquivo de teclas da janela\n");
	} else {
		uint32_t v[40], f[17];
		int ffd = sc(5, "/dev/fb0", 2, 0);
		if (ffd >= 0) sc(54, ffd, 0x4621, 0);   /* o rx pode estar mostrando a pagina 1: aqui se desenha na 0 */
		if (ffd < 0 || sc(54, ffd, 0x4600, v) < 0 || sc(54, ffd, 0x4602, f) < 0 || v[6] != 32) die("gba: sem /dev/fb0 de 32 bpp\n");
		pitch = f[11];
		int m = sc6(192, 0, pitch * v[1], 3, 1, ffd);
		if (m < 0 && m > -4096) die("gba: mmap do fb falhou\n");
		s = v[0] / 240 < v[1] / 160 ? v[0] / 240 : v[1] / 160;
		if (s < 1) die("gba: tela pequena demais\n");
		if (s > 8) s = 8;
		memset((void*) m, 0, pitch * v[1]);
		fb = (uint8_t*) m + (v[1] - 160 * s) / 2 * pitch + (v[0] - 240 * s) / 2 * 4;
		ev = sc(5, "/dev/input/event0", 0x800, 0);
	}

	uint16_t keys = 0;
	uint32_t tgt = us(), fsec = us(), nemu = 0, nrend = 0;
	int ffps = fpsf ? sc(5, "/tmp/gba.fps", 0x241, 0644) : -1;
	int dsp = sc(5, "/dev/dsp", 1, 0);
	int skipped = 0, first = 1, late = 0;
	for (;;) {
		if (win) {
			sc(19, kfd, 0, 0); sc(3, kfd, &keys, 2);
			if (keys & 0x8000) return 0;
		} else if (ev >= 0) {
			struct { uint32_t t[2]; uint16_t type, code; int32_t val; } e;
			while (sc(3, ev, &e, 16) == 16) {
				if (e.type != 1) continue;
				if (e.code == 1 && e.val == 1) return 0;
				if (e.val) keys |= keybit(e.code); else keys &= ~keybit(e.code);
			}
		}
		core->setKeys(core, keys & 1023);
		int32_t behind = (int32_t) (us() - tgt);
		/* em dia: desenha todos (60/s). Atrasado: pula 1 a cada 2; bem atrasado (>40 ms): 2 a cada 3; muito (>100 ms): 3 a cada 4 (4 a cada 5 em tela cheia) */
		int render = behind < 8000 || skipped >= (behind > 100000 ? (win ? 3 : 4) : behind > 40000 ? 2 : 1);
		gba->video.frameskip = render ? 0 : 1000;
		gba->video.frameskipCounter = render ? 0 : 1000;
		core->runFrame(core); nemu++;
		som(core, dsp);
		if (render) {
			skipped = 0; nrend++;
			if (win) {
				/* quadro igual: nao publica (o rx so acorda quando ha quadro novo) */
				if (first || memcmp(prev, vbuf, sizeof vbuf)) {
					memcpy(prev, vbuf, sizeof vbuf);
					uint32_t* o = shm_slot();
					for (int i = 0; i < 240 * 160; i++) o[i] = rgb[vbuf[i]];
					shm_pub();
				}
			} else for (int y = 0; y < 160; y++) {
				/* so vai para o framebuffer a linha que mudou */
				if (!first && !memcmp(prev + y * 240, vbuf + y * 240, 480)) continue;
				memcpy(prev + y * 240, vbuf + y * 240, 480);
				uint32_t* d = line;
				for (int x = 0; x < 240; x++) { uint32_t p = rgb[vbuf[y * 240 + x]]; for (int k = 0; k < s; k++) *d++ = p; }
				for (int k = 0; k < s; k++) memcpy(fb + (y * s + k) * pitch, line, 240 * s * 4);
			}
			first = 0;
		} else skipped++;
		tgt += 16743;
		behind = (int32_t) (us() - tgt);
		if (ffps >= 0 && (int32_t) (us() - fsec) >= 1000000) {
			char t[40]; int n = 0; uint32_t v[2] = {nemu, nrend};
			memcpy(t, "emu=", 4); n = 4;
			for (int k = 0; k < 2; k++) { char d[10]; int m = 0; uint32_t x = v[k]; do { d[m++] = '0' + x % 10; x /= 10; } while (x); while (m) t[n++] = d[--m]; if (!k) { memcpy(t + n, " render=", 8); n += 8; } }
			t[n++] = '\n'; sc(19, ffps, 0, 0); sc(4, ffps, t, n); fsec += 1000000; nemu = nrend = 0;
		}
		if (behind < -2000) {
			/* adiantado: dorme so a parte grossa (o timer do kernel e de 10 ms; msleep >= 10 nunca passa do pedido) e cede a CPU ate o instante certo */
			if (behind < -12000) msleep((-behind - 2000) / 1000);
			while ((int32_t) (us() - tgt) < 0) sc(158, 0, 0, 0);
		} else {
			if (behind > 200000) tgt = us();
			/* atrasado: cede a CPU; so dorme um tick (10 ms) a cada 8 quadros */
			if (win) { if (++late & 7) sc(158, 0, 0, 0); else msleep(1); }
		}
	}
}
