# 01 — Menos tearing (2 páginas no QEMU, vsync por TSC no hardware) + QEMU sempre 1280x720
**Zip:** patch-01.zip (sobre o patch-00)

## Problema
O `rx` copiava o quadro direto para a tela visível: a cópia era vista pela metade (tearing). No hardware, `wait_vsync` cedia a CPU a cada 32 leituras da porta 0x3DA; se outra tarefa ficava 10 ms com a CPU, a borda do retraço passava e o blit começava no meio do quadro.
## Solução
- **QEMU/Bochs VGA (2 páginas):** `fb.rs::dispi_pages` programa o modo direto nos registradores Bochs VBE (portas 0x1CE/0x1CF): sempre 1280x720x32, pitch = w*4, e usa a VRAM como 2 páginas de h linhas. `ioctl 0x4621` (arg = página) troca `Y_OFFSET` (instantâneo; falha com EINVAL se o fb não tem 2 páginas). `fb::vsize()` = pitch*h*páginas (limite de mmap/write/lseek e do write-combining). O console do kernel desenha na página visível (`row_ptr` soma PAGE).
- **rx (`blit` em desenho.c):** com `fon` (ioctl 0x4621 aceito) mapeia 2*H linhas, copia para a página escondida a união do retângulo sujo deste quadro com o do quadro anterior (`px0..py1`), troca de página e não espera vsync. Sem `fon` tudo igual a antes (cópia direta + vsync). Após `mode_set`/init o "retângulo anterior" é a tela toda.
- **Hardware (sem 2 páginas):** `wait_vsync` mede o período do quadro com `pit::micros` (média móvel), dorme até ~2,5 ms antes da borda prevista (`task::sleep_us`) e só então lê 0x3DA em laço apertado, sem `yield`. Se a porta não responde, desiste como antes.
- `pkg/mgba` (tela cheia) seleciona a página 0 antes de desenhar.
## Arquivos
kernel/src/fb.rs, kernel/src/fd.rs, userland/rx.c (variáveis), pkg/openbox/src/{desenho,entrada,wallpaper}.c, pkg/mgba/src/ferrix.c, docs.
## Como testar
`make userland && make -s 2>&1 | tail -20 && make run`. No QEMU: log "fb: Bochs VBE 1280x720 pitch 5120 paginas 2"; arrastar janela sem rasgos; Ajustes > Tela > trocar resolução e voltar; `gba -f` e sair. No 2133: arrastar janelas / GBA em janela e comparar o tearing.
## Testado de fato
`fb.rs` passa em `cargo check` num crate com stubs (host); rx.c compila; imagem com o kernel ANTIGO + rx novo sobe no QEMU 8.2 (caminho sem 2 páginas, desktop normal). **Kernel novo NÃO foi compilado nem iniciado** (sem rust-src no ambiente): o flip em si e o vsync por TSC não rodaram.
## Riscos e limites
- QEMU: se o QEMU ignorar Y_OFFSET (versões muito antigas) a tela fica na página 0 e o rx desenharia na 1 (tela parada): reverter ou pedir `fon=0` (ioctl 0x4621 → EINVAL no kernel).
- Hardware real não ganha 2 páginas (VBE 4F07 não testável); só a sincronia melhora. Cópias maiores que o retraço ainda podem rasgar no fim do quadro; preempção durante o blit também.
- A palavra `1280x720` forçada só vale se o registro Bochs responde (0xB0C0..); no 2133 nada muda.
## Como reverter
Restaurar fb.rs/fd.rs e os .c do patch-00 (o rx sem o ioctl 0x4621 cai no caminho antigo).
