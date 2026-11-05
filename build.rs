fn main() {
    println!("cargo:rerun-if-changed=assets/gfx");
    println!("cargo:rerun-if-changed=build.rs");
}
