//! Link wiring for the llama.cpp engine libraries.
//!
//! The engine itself stays C++ (llama.cpp, pinned commit, built by
//! the existing CMake flow into shared libraries). This crate links
//! those libraries only when the builder says where they are:
//! PA_LLAMA_LIB_DIR points at the directory holding libllama.so,
//! libggml.so, libggml-cpu.so and libggml-base.so (the host build
//! under build/llama-host/bin for smoke tests, the Android build
//! under build/llama-android/bin for the APK). With the variable
//! unset the crate still compiles and its pure-Rust tests run; only
//! the smoke binary and the Android core need the real libraries.

fn main() {
    println!("cargo:rerun-if-env-changed=PA_LLAMA_LIB_DIR");
    if let Ok(dir) = std::env::var("PA_LLAMA_LIB_DIR") {
        println!("cargo:rustc-link-search=native={dir}");
        println!("cargo:rustc-link-lib=dylib=llama");
        println!("cargo:rustc-link-lib=dylib=ggml");
        println!("cargo:rustc-link-lib=dylib=ggml-cpu");
        println!("cargo:rustc-link-lib=dylib=ggml-base");
        println!("cargo:rustc-link-lib=dylib=mtmd");
        // The chat template thinking shim and the common layer
        // it wraps (NG10 R3b, shim/ in this crate). Staged in
        // the same directory by the llama build flow; the shim
        // links first because it depends on common, which
        // depends on llama and ggml.
        println!("cargo:rustc-link-lib=dylib=pa_chat_templates");
        println!("cargo:rustc-link-lib=dylib=llama-common");
    }
}
