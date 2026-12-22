use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=PATH");
    if let Ok(output) = Command::new("llvm-config").arg("--version").output() {
        let ver = String::from_utf8_lossy(&output.stdout);
        println!("cargo:warning=detected system llvm version: {}", ver.trim());
    }
}
