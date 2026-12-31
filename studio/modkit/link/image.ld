/* A set of mods. BASE is given by the studio. */
ENTRY(MKW_IMAGE)
SECTIONS {
  . = BASE;
  .header : { KEEP(*(.header)) }
  .text : { *(.text .text.*) }
  .rodata : { *(.rodata .rodata.* .got .got2 .sdata .sdata.* .sdata2 .sdata2.*) }
  .data : { *(.data .data.*) *(.bss .bss.* .sbss .sbss.* COMMON) . = ALIGN(32); BYTE(0); . = ALIGN(32); }
  /DISCARD/ : { *(.comment .gcc_except_table* .eh_frame* .note* .gnu.attributes) }
}
