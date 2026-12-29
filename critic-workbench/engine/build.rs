//! Build script: only the wasm32 build needs help. The
//! tree-sitter grammars are C; for wasm32-unknown-unknown
//! there is no libc to link, so csys/shim.c (the
//! freestanding libc stubs described in src/cshim.rs) is
//! compiled into the crate. Native targets skip this
//! entirely and use the system libc.

fn main() {
    println!("cargo:rerun-if-changed=csys/shim.c");
    println!("cargo:rerun-if-changed=csys/include");
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.starts_with("wasm32") {
        return;
    }
    cc::Build::new()
        .file("csys/shim.c")
        .include("csys/include")
        .compile("critic_cshim");
}
