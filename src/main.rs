#[cfg(all(target_os = "macos", any(target_arch = "aarch64", target_arch = "x86_64")))]
mod mac;
#[cfg(all(target_os = "macos", any(target_arch = "aarch64", target_arch = "x86_64")))]
fn main() {
    mac::run()
}
#[cfg(not(all(target_os = "macos", any(target_arch = "aarch64", target_arch = "x86_64"))))]
fn main() {
    eprintln!("Rhodium.app requires macOS. Use cargo run --release --bin lab for headless measurements.");
}
