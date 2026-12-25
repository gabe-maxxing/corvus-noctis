# Direct boot laboratory

Use [the USB image](USB_BOOT.md) for UEFI and legacy PCs. These additional kernels are for bootloaders that explicitly support their entry protocols. No Linux userspace, Android runtime or installed host OS is required on the target. All tests below use QEMU. No physical board has been verified.

## Build and test

On Ubuntu 24.04, install Rust stable via rustup, Python 3, NASM, mtools, device-tree-compiler, qemu-system-arm, qemu-system-x86 and qemu-system-misc. Install the [USB build prerequisites](USB_BOOT.md) as well.

```sh
rustup target add armv7a-none-eabi aarch64-unknown-none-softfloat riscv64imac-unknown-none-elf
python3 tools/usb.py
python3 tools/direct.py
python3 tools/direct_test.py
```

The test checks the ready line, architecture-specific shell output and a calculation on all four targets. It injects PS/2 keys and inspects VGA memory on BIOS. On ARM64 it adds a simulated display to the QEMU device tree and checks for rendered pixels in guest RAM.

## Run one serial shell

From the repository root, use one of these commands. The CI artifact **corvus-direct** contains the three files for `target/direct/`. Type `help` or `calc 7*8`. Use Ctrl+A followed by X to exit QEMU.

```sh
qemu-system-arm -M virt -cpu cortex-a15 -nic none -nographic -kernel target/direct/armv7.bin
qemu-system-aarch64 -M virt -cpu cortex-a72 -nic none -nographic -kernel target/direct/arm64.bin
qemu-system-riscv64 -M virt -nic none -nographic -kernel target/direct/riscv64.elf
```

## Boot contracts

| Kernel | Loader and minimum interfaces |
| --- | --- |
| armv7.bin | Little-endian ARMv7-A, privileged ARM state, generic timer, MMU off, load at 0x40010000, DTB in r2 |
| arm64.bin | [AArch64 Image protocol](https://docs.kernel.org/arch/arm64/booting.html), MMU off, DTB in x0, virtual counter, 512 KiB offset from a 2 MiB aligned base |
| riscv64.elf | RV64IMAC supervisor entry at 0x80200000 with one boot hart, device tree in a1, timebase-frequency and legacy SBI console |
| BIOS kernel embedded in USB | i686 with SSE2, at least 576 KiB conventional RAM, BIOS extended disk reads on the boot device, VGA and PS/2 set 1 or COM1. The i686 Linux target supplies Rust core and ELF conventions only. The loader enters protected mode and the kernel supplies its own memory primitives |

Use trusted, valid hardware descriptions. The loader must reserve separate physical memory for the image including BSS and stack, DTB and any framebuffer. ARM serial input requires a configured PL011 selected by an absolute root-level `/chosen/stdout-path`. Optional graphics use a root or chosen child with `simple-framebuffer` and 32-bit XRGB, ARGB, XBGR or ABGR pixels. No nested bus translation, native display initialization, touch, networking or persistent storage is provided on these paths.

## Phones and tablets

**Do not flash these binaries to phone partitions.** An ARM64 Image alone does not implement an [Android boot image](https://source.android.com/docs/core/architecture/bootloader/boot-image-header). A phone port needs a compatible bootloader, model-specific hardware information, working display and input. Bootloader unlocking may erase user data. No unlock or flashing step is part of this project. [Apple's signed boot chain](https://support.apple.com/en-mk/guide/security-pdf/secb3000f149/1/web/1) does not load these kernels on iPhones or iPads.
