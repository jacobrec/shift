use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/gfx");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=export_assets.sh");
    match Command::new("bash").arg("./export_assets.sh").status() {
        Ok(status) if status.success() => {}
        _ => println!("cargo:warning=export_assets.sh failed, using existing pngs"),
    }
}
