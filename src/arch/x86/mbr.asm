; Read Corvus from the post-MBR gap of this USB image. No write services.
bits 16
org 0x7c00
    cli
    xor ax,ax
    mov ss,ax
    mov sp,0x7c00
    mov ds,ax
    mov es,ax
    cld
    sti
    mov [drive],dl
    mov ax,3
    int 0x10
    int 0x12
    cmp ax,576
    jb fail
    ; The i686 Rust core requires SSE2. Refuse an older CPU.
    mov eax,1
    cpuid
    test edx,1 << 26
    jz fail
    mov ah,0x41
    mov bx,0x55aa
    mov dl,[drive]
    int 0x13
    jc fail
    cmp bx,0xaa55
    jne fail
    test cx,1
    jz fail
.next:
    mov si,packet
    mov word [packet+2],64
    mov dl,[drive]
    mov ah,0x42
    int 0x13
    jc fail
    add word [packet+6],0x800
    add word [packet+8],64
    dec byte [chunks]
    jnz .next
    cli
    lgdt [gdtr]
    mov eax,cr0
    and eax,~12
    or eax,3
    mov cr0,eax
    jmp 8:protected
fail:
    mov ax,0x0e45
    xor bx,bx
    int 0x10
    cli
.halt:
    hlt
    jmp .halt
align 8
gdt:
    dq 0,0x00cf9a000000ffff,0x00cf92000000ffff
gdtr:
    dw 23
    dd gdt
drive: db 0
chunks: db CHUNKS
align 4
packet:
    db 16,0
    dw 64,0,0x1000
    dq 1
bits 32
protected:
    mov ax,16
    mov ds,ax
    mov es,ax
    mov ss,ax
    mov fs,ax
    mov gs,ax
    mov eax,cr4
    or eax,0x600
    mov cr4,eax
    fninit
    jmp 0x10000
times 440-($-$$) db 0
