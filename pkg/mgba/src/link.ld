ENTRY(_start)
SECTIONS {
	. = 0x08048000 + SIZEOF_HEADERS;
	.text : { *(.text.start) *(.text .text.*) }
	.rodata : { *(.rodata .rodata.*) }
	.data : { *(.data .data.*) }
	_edata = .;
	.bss : { *(.bss .bss.*) *(COMMON) }
	. = ALIGN(16);
	_end = .;
	/DISCARD/ : { *(.note*) *(.comment) *(.eh_frame*) }
}
