# The chat template thinking shim (NG10 R3b)

`pa_chat_templates.cpp` is a small C++ shim over llama.cpp's
common chat template layer. It exists because the pinned
llama.cpp (4530d1c) keeps thinking control in that C++ layer
only: `common_chat_templates_apply` renders a model's jinja
template with an `enable_thinking` input, and
`common_chat_templates_support_enable_thinking` reports whether
a template declares the variable. There is no C API for either,
which is what the NG10 R1 spike recorded as Branch B. The
original AndroidHarness reached the same functions from its own
C++ bridge (`local_chat.cpp`, built with `LLAMA_BUILD_COMMON`).
This shim is the same move in our shape: two `extern "C"`
functions, no state, bound from `core/04-inference`'s sys layer
and used by `prompt.rs` only when a caller supplies a thinking
instruction for the turn.

## Build

The shim and the common library are built inside the existing
llama.cpp build trees (the trees are already configured with
`LLAMA_BUILD_COMMON=ON` and `LLAMA_CURL=OFF`):

    cmake --build <llama-build> --target llama-common
    c++ -std=c++17 -fPIC -shared \
        -I<llama.cpp>/common -I<llama.cpp>/include -I<llama.cpp>/ggml/include \
        pa_chat_templates.cpp \
        -L<llama-build>/bin -lllama-common -lllama -lggml -lggml-base \
        -o <llama-build>/bin/libpa_chat_templates.so

The Android build uses the NDK clang++ with the tree's own
target and sysroot flags and one addition that matters:
`-static-libstdc++`. Without it the shim links
`libc++_shared.so`, which the APK does not carry and no other
engine library needs; with it the shim's NEEDED list is the
shipped siblings plus system libraries only, which the
release readelf sweep verifies.

`libllama-common.so` as built carries roughly 94 MB of debug
symbols (about 5 MB stripped). The release flow strips the
common library and the shim when packaging them, the same
treatment `libphoneagent.so` already gets; the other engine
libraries keep shipping as their build produces them.

The outputs (`libllama-common.so`, `libpa_chat_templates.so`) are
staged beside `libllama.so` in the directory `PA_LLAMA_LIB_DIR`
points at; `core/04-inference`'s build script links them under
the same gate as the llama libraries themselves. The Android
release flow copies both into the APK beside the other engine
libraries (see `app-android/build.sh`).

## The honesty rule

The shim is only ever asked to render when the caller carries a
resolved thinking instruction AND the model's template reports
`enable_thinking` support. A model whose template does not
declare the variable renders through the classic
`llama_chat_apply_template` path, byte for byte as before this
release: the picker's TOGGLE wording for local models matches
the original's local provider, which has the same property.
Nothing in this folder claims an effect the engine did not
perform.
