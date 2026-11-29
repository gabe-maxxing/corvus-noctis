// Shared host-side input for the kernel and the web build scripts.
use qrcodegen::{QrCode, QrCodeEcc};
use std::{env, fs, path::Path};

pub fn generate(supporters: &Path) {
    println!("cargo:rerun-if-changed={}", supporters.display());
    let out = env::var_os("OUT_DIR").expect("Cargo build output");
    let out = Path::new(&out);
    let mut credits = String::new();
    let source = fs::read_to_string(supporters).expect("read SUPPORTERS.md");
    let mut in_tier = false;
    for line in source.lines().map(str::trim) {
        if line.starts_with('#') {
            in_tier = false;
            if let Some(tier @ ("Crow" | "Nest" | "Lantern" | "Murder")) = line.strip_prefix("## ") {
                credits.push_str(&format!("(o)> {tier}\n"));
                in_tier = true;
            }
        } else if in_tier {
            if let Some(name) = line.strip_prefix("- ").filter(|s| !s.is_empty()) {
                credits.push_str(&format!("     {name}\n"));
            }
        }
    }
    fs::write(out.join("supporters.txt"), credits).expect("write supporter credits");

    let url = "https://corvus.gent/support";
    let qr = QrCode::encode_text(url, QrCodeEcc::Medium).expect("encode donation URL");
    let mut ascii = String::new();
    // Two columns per module and a four-module quiet zone for monospace terminals.
    for y in -4..qr.size() + 4 {
        for x in -4..qr.size() + 4 {
            ascii.push_str(if qr.get_module(x, y) { "##" } else { "  " });
        }
        ascii.push('\n');
    }
    fs::write(out.join("donate-url.txt"), url).expect("write donation URL");
    fs::write(out.join("donate-qr.txt"), ascii).expect("write donation QR");
}
