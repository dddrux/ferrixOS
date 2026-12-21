# 90 — MP2a: assembly so em arch/
- Rotinas globais em `kernel/src/arch/x86/` (entrada, troca de tarefa, vetores, thunk da BIOS, vmport, copias do f3dbench).
- Instrucoes soltas viraram funcoes em `arch/x86.rs` (cr4, msr, tsc, fxsave, gdt, idt...).
- Todo `global_asm!` declara a propria secao (antes alguns herdavam a do bloco anterior e quebraram ao mudar de arquivo).
- `stubs.S` continua no lugar, incluido por `arch/x86/vetores.rs`.
- Falta (MP2b): portas de E/S chamadas direto fora de `arch/`.
