fn main() {
    // include_dir does not track file changes on stable Rust.
    println!("cargo:rerun-if-changed=../../templates");
}
