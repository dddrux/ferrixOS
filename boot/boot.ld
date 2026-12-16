OUTPUT_FORMAT(elf32-i386)
ENTRY(_boot)
SECTIONS {
  . = 0x7C00;
  .boot : { KEEP(*(.boot)) }
  /DISCARD/ : { *(.text*) *(.data*) *(.rodata*) *(.bss*) *(.eh_frame*) *(.comment) *(.note*) }
}
