use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/gfx");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=export_assets.sh");
    let status_result = if cfg!(target_os = "windows") {
        Command::new("C:/Program Files/Git/bin/bash.exe").arg("./export_assets.sh").status()
    } else {
        Command::new("bash").arg("./export_assets.sh").status()
    };
    match status_result {
        Ok(status) if status.success() => {}
        _ => println!("cargo:warning=export_assets.sh failed, using existing pngs"),
    }
}
