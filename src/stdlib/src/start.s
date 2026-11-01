# Starting entry point
#
# © Stephen Marz
# 10 August 2026

.section .text
.global _start
_start:
    # Clear the BSS section.
    la      t0, __bss_start
    la      t1, __bss_end
1:
    bge     t0, t1, 1f
    sd      zero, (t0)
    addi    t0, t0, 8
    j       1b
1:
    # Set the global pointer
.option push
.option norelax
    la      gp, __global_pointer$
.option pop
    # Find argc (comes from kernel)
    lwu     a0, 0(sp)
    # Find argv (comes from kernel)
    addi    a1, sp, 8
    # Find envp (comes from kernel)
    # Scale argc * 8 (every argv[x] is an 8-byte pointer)
    slli    t0, a0, 3
    # Add to the end of argv, this is argv[argc], which is NULL terminator
    add     a2, a1, t0
    # Add 8 bytes to get to envp, which is at argv[argc+1]
    addi    a2, a2, 8
    # Initialize runtime systems (this calls into stdlib)
    call    rust_stdlib_start
    # rust_stdlib_start does not return, but if it does
    # just stay here looping forever.
    j       .
.size _start, . - _start
.type _start, function   
