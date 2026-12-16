fn main() {
    println!("cargo:rustc-link-lib=usb-1.0");
    println!("cargo:rerun-if-changed=build.rs");
}
