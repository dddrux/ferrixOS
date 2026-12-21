# 92 — MP3a: BootInfo
- `kcore/src/bootinfo.rs`: mapa de memoria e disco de boot, no formato que qualquer boot deve entregar.
- `arch::boot_info()` e `arch::disco_boot()` sao os unicos que sabem onde o setor de boot BIOS deixa os dados.
- O setor de boot nao mudou.
- Falta (MP3b): framebuffer, ACPI e paginacao.
