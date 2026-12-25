# Try Corvus from a USB stick

This experimental image contains unsigned IA32, x86_64 and ARM64 EFI applications plus an experimental x86 legacy BIOS loader. It runs in RAM with firmware services active. It can read a disk's first logical block for diagnostics. Corvus has no installation or disk-write path.

## Build or download

Download and extract the **corvus-uefi** artifact from a successful CI run, or install stable Rust, Python 3, NASM and mtools. From the repository root, add the targets and LLVM tools once and build.

```sh
rustup target add x86_64-unknown-uefi aarch64-unknown-uefi i686-unknown-uefi i686-unknown-linux-gnu
rustup component add llvm-tools-preview
python3 tools/usb.py
```

The build produces `target/corvus-usb.img`, a 65 MiB MBR image with one FAT32 EFI System Partition containing `EFI/BOOT/BOOTX64.EFI`, `EFI/BOOT/BOOTIA32.EFI` and `EFI/BOOT/BOOTAA64.EFI`. The BIOS loader reads a separate kernel from the gap before that partition. Copying EFI files alone loses BIOS support. No physical drive is opened by the build. On Ubuntu 24.04 with qemu-system-x86, qemu-system-arm, ovmf, ovmf-ia32 and qemu-efi-aarch64 installed, run `python3 tools/uefi_test.py` to test the image in QEMU.

## Prepare and boot

1. **Flashing erases the entire selected USB stick.** Back it up. Unplug other removable drives. In GNOME Disks choose the spare USB stick by model, serial and size. Verify it disappears when unplugged and reappears when reconnected. Stop if uncertain. Use **Restore Disk Image** on that stick with the extracted .img. Never select an internal drive. Eject when complete.
2. Save work and photograph original firmware settings. Before changing Secure Boot, confirm access to the [BitLocker recovery key](https://support.microsoft.com/en-gb/windows/security/encryption/find-your-bitlocker-recovery-key) from another device if Windows encryption is enabled. Keep the key private. Have any Linux disk unlock passphrase available. Do not clear the TPM, delete signing keys or change storage mode.
3. **A first.** On the gaming laptop use the one-time UEFI boot menu and select USB. If firmware rejects the unsigned binary, temporarily disable Secure Boot only if permitted and recovery information is available. If settings are managed, stop. Leave the internal boot order alone.
4. Look for the Corvus header and prompt. Test a wired USB keyboard first with `about`, `help`, `calc 2+3` and `uptime`. Check the corners, text size, arrow-key history and F1 help. Then try the built-in keys. Record any blank screen or freeze and the last visible text.
5. **B second.** Shut down the Surface Book with the base attached. Insert the boot stick. Hold volume down, press and release power, then release volume down at the logo. Connect the external keyboard once the USB boot starts. If needed, enter Surface UEFI with volume up and power to check USB boot and Secure Boot. Follow [Microsoft's Surface USB instructions](https://support.microsoft.com/en-au/surface/drivers-firmware/boot-surface-from-a-usb-device). Repeat the same checks. Leave the base attached.

### Older x86 PCs

On a BIOS-only PC with SSE2, select the USB hard disk entry. Expect an 80×25 VGA terminal. Use PS/2 or firmware keyboard emulation. The graphical interface and UEFI shortcuts require the UEFI entry. Keep modern machines in UEFI mode.

## Return to your usual OS

Power off after testing, holding the power button if needed. Remove the stick. Re-enter firmware and restore any changed settings, including Secure Boot, before booting the original internal OS. If Windows requests recovery, match the key ID with your saved key. Do not reset the device or format a drive. The same rollback applies after a failed boot.

See [hardware status and limitations](HARDWARE.md).
