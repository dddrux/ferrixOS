# Estado do Wi-Fi

[Patch 109](patches/109-wifi.md) — DHCP via QEMU/passt validado pelo USB. MP9 parcial. Próxima etapa no HP 2133 é validar a escuta física da BCM4311 e implementar TX/RX contínuo.

[Patch 110](patches/110-rede-boot.md) — quatro correções do relatório 109, boot BIOS com MBR corrigido, armazenamento persistente e DHCP em duas interfaces. Wi-Fi nativo pendente.

[Patch 111](patches/111-dhcp.md) — corrigida a espera de rede no terminal gráfico. Testado com e sem enlace em QEMU.

[Patch 112](patches/112-web.md) — leitura de links e destinos HTTP testada em QEMU. HTTPS continua pendente.

[Patch 113](patches/113-uefi-browser.md) — UEFI IA32 e X64 em diagnóstico. Console web do desktop BIOS validado em Chromium.

[114](patches/114-resgate.md) — 52 comandos novos validados em IA32 e X64, RTL8139 opcional e cópia esparsa. [Teste do Chrome no anfitrião](CHROME.md).

[115](patches/115-navegador.md) — Navegador nativo HTTP com janela, histórico e links no desktop BIOS i686.

[117](patches/117-chrome.md) — HTTPS, CSS e JavaScript via Chrome no Linux, com janela no Ferrix. O console UEFI X64 roda um ELF64 Rust incorporado. Chrome nativo ainda pendente.
