# Suspender (S3) real — plano em etapas
Cada etapa é um patch; só avança quando a anterior foi validada. Teste no QEMU: `-global PIIX4_PM.disable_s3=0` e, no monitor, `system_wakeup`.
1. **(48, feito)** Ler FACS (`kcore::acpi::parse_facs`, comando `acpi`): hw_sig, wake_vec, flags. Sem alterar o estado da máquina.
2. Trampolim de retomada em modo real (<1 MiB) que volta ao modo protegido e restaura GDT/IDT/CR0/CR3/CR4/segmentos/ESP (reaproveitar o thunk de `bios.rs`); gravar `wake_vec` no FACS; escrever SLP_TYP|SLP_EN do `_S3_` em PM1a/PM1b. Validar no QEMU, sem hardware.
3. Recolocar dispositivos: PIC, PIT, teclado/mouse, framebuffer, USB (UHCI/EHCI), disco, rede/Wi‑Fi; sincronizar disco/log antes de dormir.
4. HP 2133: vídeo (VIA Chrome9) e EC pós-retomada, Wi‑Fi, botão/tampa. Só com (VIS) no aparelho; manter "Apagar a tela" como alternativa.
Risco: dormir sem etapa 2 pronta = reinício a frio (perde a sessão). Por isso o menu continua em "Apagar a tela" até a etapa 3.
