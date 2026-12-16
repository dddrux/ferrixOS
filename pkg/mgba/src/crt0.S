	.section .text.start, "ax"
	.globl _start
_start:
	cld
	xorl %ebp, %ebp
	movl %esp, %eax
	andl $-16, %esp
	subl $12, %esp
	pushl %eax
	call ferrix_main
	pushl %eax
	call ma_exit
1:	jmp 1b
	.section .note.GNU-stack,"",@progbits
