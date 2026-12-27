#[cfg(all(
    target_os = "macos",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
mod mac;
#[cfg(all(
    target_os = "macos",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
fn main() {
    mac::run()
}
#[cfg(not(all(
    target_os = "macos",
    any(target_arch = "aarch64", target_arch = "x86_64")
)))]
fn main() {
    eprintln!(
        "Rhodium.app requires macOS. To time a headless Rhodes performance, run\n  \
         cargo run --release --bin lab -- live 48000 64 score"
    );
}
