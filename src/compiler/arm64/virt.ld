ENTRY(_start)
SECTIONS {
  . = 0x40080000;
  .text : { KEEP(*(.text.boot)) *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .data : { *(.data .data.*) }
  .bss (NOLOAD) : { *(.bss .bss.* COMMON) }
  . = ALIGN(16);
  . += 0x100000;
  __stack_top = .;
  ASSERT(__stack_top <= 0x48000000, "image too large for 128 MiB RAM")
  /DISCARD/ : { *(.comment .note* .eh_frame*) }
}
