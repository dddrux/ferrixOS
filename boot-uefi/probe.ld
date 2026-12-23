ENTRY(ferrix_start)
PHDRS { code PT_LOAD FLAGS(5); }
SECTIONS {
  . = 0x1000;
  .text : { *(.text*) *(.rodata*) } :code
  /DISCARD/ : { *(.eh_frame*) *(.comment) *(.note*) *(.dynamic) *(.dyn*) *(.gnu*) *(.hash) }
}
