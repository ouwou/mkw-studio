/* In the unused low memory, below the studio's own code at 0x80002A00. */
ENTRY(mkw_stub)
SECTIONS {
  . = 0x80001800;
  .head : { KEEP(*(.head)) }
  .text : { KEEP(*(.text.stub)) *(.text .text.*) }
  .rodata : { *(.rodata .rodata.* .got .got2 .sdata .sdata.* .sdata2 .sdata2.*) }
  .data : { *(.data .data.*) *(.bss .bss.* .sbss .sbss.* COMMON) . = ALIGN(4); BYTE(0); . = ALIGN(4); }
  /DISCARD/ : { *(.comment .gcc_except_table* .eh_frame* .note* .gnu.attributes) }
  ASSERT(. <= 0x80001C00, "the boot code has outgrown its place")
}
