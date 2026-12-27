fn main() {
    println!("cargo:rerun-if-changed=src/icon.res");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins={dir}/src/icon.res");
    } else {
        println!("cargo:warning=значок exe добавляется только при сборке MSVC");
    }
}
