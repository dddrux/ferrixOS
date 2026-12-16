ENTRY(_start)
SECTIONS {
  . = 0x10000;
  .text : { *(.text._start) *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .data : { *(.data .data.*) }
  .kmods : { __kmods_start = .; KEEP(*(.kmods)) __kmods_end = .; }
  . = ALIGN(16);
  __modpack = .;                 /* mkimage anexa aqui o pacote de modulos externos (.ko) */
  . += 0x8000;                   /* reserva de 32 KiB; fora do arquivo, o .bss vem depois */
  . = 0x100000;                  /* .bss acima de 1 MiB: sem limite de EBDA/video; mem.rs comeca o heap depois dele */
  __bss_start = .;
  .bss : { *(.bss .bss.*) *(COMMON) }
  __bss_end = .;
  __kernel_end = .;
  /DISCARD/ : { *(.eh_frame*) *(.comment) *(.note*) }
}
