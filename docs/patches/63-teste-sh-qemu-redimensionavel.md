# 63 — teste.sh: QEMU 1280x720 redimensionavel

- `teste.sh`: chama `make run` com `QVGA=VGA,edid=on,vgamem_mb=64,xres=W,yres=H` (tamanho inicial pelo EDID) e display gtk `zoom-to-fit=off`.
- Makefile: novas variaveis `QRAM`, `QVGA`, `QEXTRA` (padroes iguais aos de antes).
- Desktop (`entrada.c`): a cada 250 ms consulta `FBIO_RESIZE` (0x46F4, EDID do `bochs.rs`) e, se o tamanho pedido ficou estavel por 2 consultas, chama `mode_set`. Sem o ioctl (PC real) para de consultar. Nao age durante arrasto, GBA, tela de confirmar modo ou desligamento.
- Ajustes > Personalizar > "Janela do QEMU" (`seguir`): Seguir tamanho (padrao) / Tamanho fixo.
- Kernel/`bochs.rs`/`fb.rs` ja aceitavam qualquer resolucao (multiplo de 8, limitada pela VRAM/2): nao mudaram.
