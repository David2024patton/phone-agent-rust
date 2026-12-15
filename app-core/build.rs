//! Link wiring for the llama.cpp engine libraries, following the
//! same pattern as `core/04-inference/build.rs`.
//!
//! The Android core links the llama.cpp shared libraries only
//! when the builder says where they are: PA_LLAMA_LIB_DIR points
//! at the directory holding libllama.so, libggml.so,
//! libggml-cpu.so and libggml-base.so (the host build under
//! build/llama-host/bin for host checks, the Android build under
//! build/llama-android/bin for the APK). With the variable unset
//! the crate still compiles; only the final link of the cdylib
//! and its tests need the real libraries.

fn main() {
    println!("cargo:rerun-if-env-changed=PA_LLAMA_LIB_DIR");
    if let Ok(dir) = std::env::var("PA_LLAMA_LIB_DIR") {
        println!("cargo:rustc-link-search=native={dir}");
        println!("cargo:rustc-link-lib=dylib=llama");
        println!("cargo:rustc-link-lib=dylib=ggml");
        println!("cargo:rustc-link-lib=dylib=ggml-cpu");
        println!("cargo:rustc-link-lib=dylib=ggml-base");
    }
}
