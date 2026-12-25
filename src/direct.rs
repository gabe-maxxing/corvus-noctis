// Single-core shell for direct boot protocols, with optional simple-framebuffer.
#[cfg(target_arch="riscv64")]
#[path="arch/riscv64/direct.rs"]
mod platform;
#[cfg(target_arch="arm")]
#[path="arch/arm/direct.rs"]
mod platform;
#[cfg(target_arch="aarch64")]
#[path="arch/aarch64/direct.rs"]
mod platform;
#[cfg(target_arch="x86")]
#[path="arch/x86/bios.rs"]
mod platform;

mod uart {
    pub fn protocol(text: &str) {
        for byte in text.bytes() {
            if byte == b'\n' { super::platform::send(b'\r'); }
            super::platform::send(byte);
        }
    }

    // Preserve a pending byte across interpreter cancellation polls.
    static mut PENDING: Option<u8> = None;
    pub fn interrupt_requested() -> bool {
        unsafe {
            if let None = PENDING { PENDING = super::platform::receive(); }
            if PENDING == Some(3) { PENDING = None; return true; }
        }
        false
    }
    pub fn next()->Option<u8>{
        unsafe{core::ptr::replace(&raw mut PENDING,None)}.or_else(super::platform::receive)
    }
}

// The loader owns the DTB and must supply a valid immutable blob outside the
// kernel and stack. No disks are discovered or accessed by this entry point.
#[no_mangle]
unsafe extern "C" fn direct_main(dtb:*const u8)->!{
    let tree=if dtb.is_null(){None}else{fdt::Fdt::from_ptr(dtb).ok()};
    let frequency=platform::init(tree.as_ref());
    let start=platform::ticks();
    if tree.as_ref().and_then(|tree|ramfb::backend::init(tree)).is_some(){
        let mut console=Console::new();
        let logo=Frames::load().filter(|f| f.width<=112 && f.height<=84);
        console.draw_chrome(logo.as_ref());
        *CONSOLE.0.get()=Some(console);
    }
    banner();
    print("CORVUS READY\ncorvus> ");
    let shell=&mut *SHELL.0.get();
    loop {
        let ms=platform::ticks().wrapping_sub(start)/(frequency/1000).max(1);
        shell.tick(ms);
        if let Some(byte)=uart::next(){shell.feed(byte);}
        if let Some(console)=screen(){console.update_chrome(ms,false);}
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo)->!{
    uart::protocol("CORVUS PANIC\n");
    loop {core::hint::spin_loop()}
}
