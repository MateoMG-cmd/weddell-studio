fn main() {
    // Sin esto, cambiar los iconos no actualiza el que va dentro del exe.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
