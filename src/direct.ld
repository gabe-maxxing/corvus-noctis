ENTRY(_start)
SECTIONS {
    . = BASE;
    __image_start = .;
    .text : { KEEP(*(.text.boot)) *(.text .text.*) }
    .rodata : { *(.rodata .rodata.*) }
    .data : { *(.data .data.*) *(.sdata .sdata.*) *(.got .got.*) }
    .rela.dyn : ALIGN(8) { __rela_start = .; *(.rela.dyn) __rela_end = .; }
    .bss (NOLOAD) : ALIGN(16) {
        __bss_start = .;
        *(.bss .bss.* .sbss .sbss.*) *(COMMON)
        . = ALIGN(16);
        __bss_end = .;
    }
    .stack (NOLOAD) : ALIGN(16) {
        . += 0x10000;
        __stack_top = .;
    }
    ASSERT(BASE != 0x10000 || __stack_top <= 0x90000, "BIOS low memory exceeded")
    __image_size = __stack_top - __image_start;
    /DISCARD/ : { *(.eh_frame* .comment .note.* .ARM.exidx* .ARM.extab*) }
}
