/* COSC562 Linker Script For RISC-V 64-bit User Systems
 * © Stephen Marz
 * 28-Oct-2026
 *
 *   text       PT_LOAD  FLAGS(5)  = PF_R | PF_X   (read + execute)
 *   rodata     PT_LOAD  FLAGS(4)  = PF_R          (read only)
 *   data       PT_LOAD  FLAGS(6)  = PF_R | PF_W   (read + write)
 *   bss        PT_NULL  FLAGS(6)  = PF_R | PF_W   (not loaded)
 */
OUTPUT_ARCH( "riscv" )
ENTRY(_start)
MEMORY
{
  ram  (xwr) : ORIGIN = 0xABC0000000, LENGTH = 2M
}

/* FLAGS values:
 *   PF_X = 1  execute
 *   PF_W = 2  write
 *   PF_R = 4  read
 * Limine checks these flags to determine page table permissions.
 * Without explicit FLAGS the linker may produce incorrect values.
 */
PHDRS
{
    text       PT_LOAD FLAGS(5);   /* R + X — .text      */
    rodata     PT_LOAD FLAGS(4);   /* R     — .rodata    */
    data       PT_LOAD FLAGS(6);   /* R + W — .data      */
    bss        PT_NULL FLAGS(6);   /* R + W — .bss       */
}

SECTIONS
{
  PROVIDE(__memory_start = ORIGIN(ram));
  PROVIDE(__memory_end = __memory_start + LENGTH(ram));

  /* -- Read + Execute ------------------------------------------------------
   * .text.init first so the entry point lands at the very beginning of the
   * segment, which is where Limine jumps.
   */
  .text : {
    PROVIDE(__text_start = .);
    *(.text .text.*)
    PROVIDE(__text_end = .);
  } >ram AT>ram :text

  /* -- Read Only ------------------------------------------------------------*/
  .rodata : ALIGN(4096) {
    PROVIDE(__rodata_start = .);
    *(.rodata .rodata.*)
    PROVIDE(__rodata_end = .);
  } >ram AT>ram :rodata

  /* -- Read + Write ---------------------------------------------------------
   * Global pointer must be in the data segment so gp-relative addressing
   * works correctly for both .sdata and .data symbols.
   */
  .data : ALIGN(4096) {
    . = ALIGN(4096);
    PROVIDE(__global_pointer$ = . + 0x800);
    PROVIDE(__data_start = .);
    *(.sdata .sdata.*) *(.data .data.*)
    PROVIDE(__data_end = .);
  } >ram AT>ram :data

  /* -- BSS ---------------------------------------------------------------
   * PT_NULL means this segment is not present in the ELF file — the kernel
   * zeros it at boot. Must come AFTER .data so it does not interleave with
   * a loaded segment.
   *
   * NOLOAD tells the linker not to include these bytes in the output file,
   * matching PT_NULL semantics.
   */
  .bss : ALIGN(4096) {
    PROVIDE(__bss_start = .);
    *(.sbss .sbss.*) *(.bss .bss.*)
    PROVIDE(__bss_end = .);
  } >ram AT>ram :bss

  /* -- Discard --------------------------------------------------------------
    * Exception handling tables are only needed for C++ unwinding.
    * Discarding them reduces image size and avoids spurious segments.
    */
  /DISCARD/ : {
      *(.eh_frame)
      *(.eh_hdr)
      *(.eh*)
      *(.note .note.*)
      *(.comment)
  }
}
