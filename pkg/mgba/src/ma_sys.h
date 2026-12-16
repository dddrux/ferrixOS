/* ma_sys.h - camada de plataforma do motor GBA do MiniAtom.
 * Producao: ma_sys_kernel.c (int 0x80 do kernel). Teste no host: tools/gba_host_test.c (syscalls Linux). */
#ifndef MA_SYS_H
#define MA_SYS_H
#include <stdint.h>
#include <stddef.h>
void     ma_exit(int code) __attribute__((noreturn));
int      ma_pakread(void* dst, uint32_t wad_sector, uint32_t n);        /* n <= 127; -1 em erro */
int      ma_pakwrite(const void* src, uint32_t wad_sector, uint32_t n); /* n <= 8, so area gravavel */
uint32_t ma_pakfilter(void);                                           /* 4 chars do atalho ("@xxxx"), 0 = todos */
uint32_t ma_pakinfo(void);                                              /* setores do wad */
void     ma_gfxinit(void);
void     ma_gfxexit(void);
void     ma_setpal(const uint8_t* rgb768);
int      ma_blit(const uint8_t* fb, int w, int h);
int      ma_key(void);                                                  /* scancode cru ou -1 */
uint32_t ma_ticks(void);                                                /* 100 Hz */
void     ma_sleep_until(uint32_t tick);
int      ma_audio(const void* pcm, int bytes);                          /* s16 estereo 48 kHz; devolve bytes aceitos ou -1 */
void     ma_audio_stop(void);
int      ma_audio_info(int which);                                      /* -2 etapa|estado<<8|pinos<<16, -3 vendor do codec */
void     ma_puts(const char* s, int len);
/* memoria */
void*    ma_rom_buffer(size_t* max_bytes);                              /* area para a ROM */
void     ma_heap_area(void** base, size_t* size);                       /* heap do malloc */
#endif
