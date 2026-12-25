# Corvus hardware status

Tested means the named configuration reached the shell and accepted input. Record the model, firmware, image commit, GOP mode, input path and failure point before changing a physical device's status. Use **broken** for a reproduced failure.

| Device | Status | Evidence or next check |
| --- | --- | --- |
| QEMU q35 IA32 with 32-bit OVMF | tested | BOOTIA32.EFI from USB, GOP, USB keyboard and shell |
| QEMU pc with SeaBIOS | tested | Legacy USB boot, VGA text memory, PS/2 input, serial and calculation |
| QEMU virt ARMv7-A | tested | Raw kernel, Cortex-A15, device tree and serial shell |
| QEMU virt ARM64 Image | tested | Cortex-A72, device tree, serial shell and synthetic framebuffer in RAM |
| QEMU virt RISC-V 64 | tested | OpenSBI console, timer frequency from device tree and shell |
| QEMU q35 x86_64 with OVMF | tested | USB boot, GOP, COM1, PS/2 and separate xHCI USB keyboard, about command, ACPI XSDT, PCI, synthetic NVMe and AHCI sector reads |
| QEMU virt aarch64 with AAVMF | tested | USB boot, ramfb and virtio-gpu GOP, Serial I/O, xHCI USB keyboard and about command |
| QEMU virt aarch64 direct kernel | tested | Original ramfb and virtio tablet, serial and pointer HELP output agree |
| A · Linux gaming laptop, x86_64 | untested | First physical test. Try external USB, then internal keys |
| B · Intel Surface Book, generation unknown | untested | Second physical test. Bring a wired USB keyboard |
| C · Other 64-bit UEFI PCs | untested | Try the removable-media entry matching the firmware architecture |
| Physical IA32 UEFI and legacy BIOS PCs | untested | See [USB boot](USB_BOOT.md) |
| ARMv7, ARM64 and RISC-V development boards | untested | Require compatible [boot protocols](DIRECT_BOOT.md) |
| Android phones and tablets | untested | Unsupported as a phone OS. No Android boot package or touch drivers |
| iPhone, iPad and Apple Silicon Macs | untested | Unsupported boot chains |
| Other standard ARM64 UEFI boards | untested | Require working GOP, firmware keyboard support and the architectural timer |

Follow [USB boot](USB_BOOT.md) in A then B order. The [Linux Surface Aggregator registry](https://github.com/torvalds/linux/blob/master/drivers/platform/surface/surface_aggregator_registry.c) lists the Book 3 base keyboard under `ssam_node_group_sb3`. That does not establish how other generations or their preboot firmware deliver keys. Corvus can use the built-in keyboard only if firmware exposes its input. Touch and detachment are outside this test.

## Scope of the UEFI edition

* Boot Services stay active. PS/2 and xHCI/HID boot keyboards use firmware Simple Text Input. The USB keyboard test disables i8042. There is no independent USB stack after ExitBootServices.
* GOP uses the current mode. An 800×600 logical canvas scales proportionally with centered margins, including fractional and high-resolution scaling. Very small modes can lose glyph detail. RGB/BGR use direct pixels. Other modes use a RAM buffer and GOP blits. The panic screen needs a direct framebuffer.
* x64 uses a calibrated TSC and briefly switches to a copied page-table root, GDT and IDT for the breakpoint test and shell input. Lower-level mappings remain shared. Exceptions 0, 6, 13 and 14 halt with a panic in that section. Firmware handles interrupts outside it. IA32 retains firmware tables and calibrates the TSC. ARM64 UEFI uses the firmware mappings and virtual counter.
* Diagnostics use ACPI 2 XSDT checksums, PCI root bridge enumeration and one read of LBA 0 on eligible whole NVMe/SATA devices exposed by Block I/O. Firmware can expose PCI controllers without their disks, as observed with forced USB boot priority on OVMF. No filesystem mounting, disk writes or native controller drivers. No disk contents are printed.
* No installer, persistence, Wi-Fi, accelerated graphics, Apple Silicon or phone boot. Diogenes has no host bridge on standalone UEFI. Escape cancels a pending request.
