# Kernel assembly

| File | Entry point | Why assembly is needed |
| --- | --- | --- |
| [boot.S](boot.S) | `_start` | QEMU enters with no Rust call frame. The stub installs the stack from the linker script, clears BSS, then calls `kernel_main`. |

The kernel crate declares `#![no_std]` in [main.rs](main.rs). It includes the boot stub with `global_asm!`. The Rust modules under `src/` implement the console, shell, input, display and serial drivers. The AArch64 timer, wait-for-event instruction and full-system device barriers use the pinned `aarch64-cpu` register and instruction APIs.

The WebAssembly edition reuses the shell. Its timeout callback uses the browser event loop and is bound in [web/src/lib.rs](../web/src/lib.rs).
