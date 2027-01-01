// QEMU virt, one CPU, physical addressing, RAM at 0x40000000.
.section .text.boot,"ax"
.global _start
_start:
    msr daifset, #15
    ldr x0, =__stack_top
    mov sp, x0
    bl bija_main
1:  wfe
    b 1b
