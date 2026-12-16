# 11 — Chrome9: engine 2D (preencher e copiar)
**Data:** 2026-12-16 · **Zip:** patch-11.zip · **Plano:** P11 (parcial; resto em P11b)

## Problema
Preencher e rolar o console era tudo pela CPU; a rolagem lê a VRAM (sem cache), o que é lento.
## Causa
`viachrome9` só tinha o `Blitter` por software; `fb::scroll` copia VRAM→VRAM linha a linha.
## Solução — como funciona
- `drivers/viachrome9/src/accel.rs`: `Engine` programa o 2D por MMIO (BAR1+0x00..0x38, status 0x400), sequência `hw_bitblt_1` do viafb, **lembrada de memória, não conferida com o fonte nem no hardware**. 32 bpp; base e passo múltiplos de 8; até 4096x4096. Cópia sobreposta usa os bits DECX/DECY. Cada operação espera o engine ficar livre (síncrono).
- `HwBlitter` implementa `Blitter`; fora da VRAM, argumento inválido ou timeout caem no `Soft`.
- `kernel/src/accel.rs`: desligado no boot. `accel on` (root) acha a placa no PCI, zera os registradores, faz um autoteste (1 preenchimento + 3 cópias) em 3 KiB logo após a tela visível e só liga se todos os pixels baterem. Operações < 4096 pixels ficam na CPU. Reentrância (IRQ/panic) cai na CPU. Timeout desliga sozinho. Troca de resolução desliga.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| drivers/viachrome9/src/accel.rs, lib.rs | engine, blitter, testes |
| kernel/src/accel.rs, main.rs | ligação e comando `accel` |
| kernel/src/fb.rs | `fill_rect` e `scroll` tentam o engine; desliga em troca de modo |
| kernel/src/shell.rs | comando `accel` |
## Como testar
`cargo test -p viachrome9`. No 2133, no console de texto (não no desktop): `accel status`, `accel on`, depois `dmesg` para rolar a tela; `accel off` para comparar.
## Testado de fato
PC: testes do viachrome9 (38), incluindo 3000 operações contra o software num simulador; kcore (81); type-check de `accel.rs` e `fb.rs` com stubs (asm x86 removido). **Não testado:** compilação real do kernel, QEMU, HP 2133.
## Riscos e limites
- O simulador segue a mesma ideia dos registradores que o driver: não prova o hardware.
- Registrador errado pode travar a máquina ou sujar a tela no `accel on`. Reiniciar resolve (nada é salvo).
- Se MMIO exigir habilitação via sequenciador (SR1A), o autoteste só vai falhar; não foi feito.
- No QEMU responde "Chrome9 nao encontrada".
- Não acelera o desktop (`rx` compõe em RAM).
## Como reverter
Apagar os dois `accel.rs`, `mod accel`, a linha do shell, `pub mod accel` e as chamadas em `fb.rs`.
