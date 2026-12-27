SECTIONS {
  . = 0x935D8000;
  .head : { KEEP(*(.head)) }
  .text : { KEEP(*(.text.start)) *(.text .text.*) }
  .rodata : { *(.rodata .rodata.* .got .got2 .sdata .sdata.* .sdata2 .sdata2.*) }
  .data : { *(.data .data.*) *(.bss .bss.* .sbss .sbss.* COMMON) . = ALIGN(32); BYTE(0) . = ALIGN(32); }
  /DISCARD/ : { *(.comment .gcc_except_table* .eh_frame* .note* .gnu.attributes .debug*) }
}
