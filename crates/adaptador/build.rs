/// Las pruebas y el ejemplo hacen de Burbuja, así que se enlazan como ella: Windows busca sus DLL solo en System32, nunca
/// junto al ejecutable. Esto no llega a quien use este crate; cada programa lo pone en su propio `build.rs`.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/DEPENDENTLOADFLAG:0x800");
    }
}
