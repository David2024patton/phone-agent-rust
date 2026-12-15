// JNI bridge between the Java shell and llama.cpp.
// Phase 1 quick build: this C++ seam is where the Rust core
// (04-inference) plugs in later behind the same three calls.
#include <jni.h>
#include <string>
#include <vector>
#include <cstring>
#include <cstdio>
#include <csignal>
#include <fcntl.h>
#include <unistd.h>
#include "llama.h"

// Diagnostics: the bridge keeps a step marker file current (loading,
// decoding, generating token N). A signal handler leaves a last-words
// note if the native side dies, so the next launch can say where it
// stopped. The Java shell owns the log file and the share button.
static char g_step[160] = "bridge not started";
static char g_step_path[512] = "";

static void write_step_file(const char * text) {
    if (!g_step_path[0]) return;
    FILE * f = fopen(g_step_path, "w");
    if (!f) return;
    fputs(text, f);
    fclose(f);
}

static void set_step(const char * s) {
    snprintf(g_step, sizeof(g_step), "%s", s);
    write_step_file(g_step);
}

static void crash_handler(int sig) {
    char buf[256];
    int n = snprintf(buf, sizeof(buf), "CRASH signal %d during: %s", sig, g_step);
    if (g_step_path[0]) {
        int fd = open(g_step_path, O_WRONLY | O_CREAT | O_TRUNC, 0644);
        if (fd >= 0) { (void) !write(fd, buf, n); close(fd); }
    }
    _exit(128 + sig);
}

extern "C" JNIEXPORT void JNICALL
Java_net_itak_phoneagent_LlamaBridge_nativeSetDiagPath(JNIEnv * env, jobject, jstring jpath) {
    const char * path = env->GetStringUTFChars(jpath, nullptr);
    snprintf(g_step_path, sizeof(g_step_path), "%s", path);
    env->ReleaseStringUTFChars(jpath, path);
    struct sigaction sa;
    memset(&sa, 0, sizeof(sa));
    sa.sa_handler = crash_handler;
    sigaction(SIGSEGV, &sa, nullptr);
    sigaction(SIGABRT, &sa, nullptr);
    sigaction(SIGBUS, &sa, nullptr);
    set_step("bridge ready");
}

static llama_model * g_model = nullptr;
static llama_context * g_ctx = nullptr;
static const llama_vocab * g_vocab = nullptr;
static bool g_backend_ready = false;

static std::string token_piece(llama_token t) {
    char buf[256];
    int n = llama_token_to_piece(g_vocab, t, buf, sizeof(buf), 0, true);
    if (n < 0) {
        std::vector<char> big(-n);
        n = llama_token_to_piece(g_vocab, t, big.data(), (int) big.size(), 0, true);
        return std::string(big.data(), n);
    }
    return std::string(buf, n);
}

extern "C" JNIEXPORT jboolean JNICALL
Java_net_itak_phoneagent_LlamaBridge_nativeLoad(JNIEnv * env, jobject, jstring jpath, jint n_ctx, jint n_threads) {
    if (!g_backend_ready) { llama_backend_init(); g_backend_ready = true; }
    set_step("loading model");
    const char * path = env->GetStringUTFChars(jpath, nullptr);
    llama_model_params mp = llama_model_default_params();
    g_model = llama_model_load_from_file(path, mp);
    env->ReleaseStringUTFChars(jpath, path);
    if (!g_model) { set_step("model load FAILED"); return JNI_FALSE; }
    g_vocab = llama_model_get_vocab(g_model);
    llama_context_params cp = llama_context_default_params();
    cp.n_ctx = (uint32_t) n_ctx;
    cp.n_batch = 512;
    cp.n_threads = n_threads;
    cp.n_threads_batch = n_threads;
    g_ctx = llama_init_from_model(g_model, cp);
    if (!g_ctx) { set_step("context create FAILED"); return JNI_FALSE; }
    set_step("model loaded, idle");
    return JNI_TRUE;
}

extern "C" JNIEXPORT jboolean JNICALL
Java_net_itak_phoneagent_LlamaBridge_nativeGenerate(JNIEnv * env, jobject self, jbyteArray juser, jint max_tokens) {
    if (!g_model || !g_ctx) return JNI_FALSE;
    jclass cls = env->GetObjectClass(self);
    jmethodID on_token = env->GetMethodID(cls, "onTokenBytes", "([B)V");
    if (!on_token) return JNI_FALSE;

    // User text arrives as raw UTF-8 bytes (the emoji-safe road).
    jsize ulen = env->GetArrayLength(juser);
    std::string user_text;
    if (ulen > 0) {
        std::vector<jbyte> ubuf(ulen);
        env->GetByteArrayRegion(juser, 0, ulen, ubuf.data());
        user_text.assign((const char *) ubuf.data(), (size_t) ulen);
    }

    // Apply the model's own chat template (system + user, generation prompt on).
    std::string formatted;
    const char * tmpl = llama_model_chat_template(g_model, nullptr);
    if (tmpl) {
        llama_chat_message msgs[2] = {{"system", "You are a helpful assistant. Be expressive and natural; emojis are welcome when they fit the moment."}, {"user", user_text.c_str()}};
        int need = llama_chat_apply_template(tmpl, msgs, 2, true, nullptr, 0);
        if (need > 0) {
            std::vector<char> buf(need);
            llama_chat_apply_template(tmpl, msgs, 2, true, buf.data(), need);
            formatted.assign(buf.data());
        }
    }
    if (formatted.empty()) formatted = user_text;

    // Tokenize.
    int n_guess = (int) formatted.size() + 16;
    std::vector<llama_token> tokens(n_guess);
    int n_tok = llama_tokenize(g_vocab, formatted.c_str(), (int) formatted.size(), tokens.data(), n_guess, true, true);
    if (n_tok < 0) { tokens.resize(-n_tok); n_tok = llama_tokenize(g_vocab, formatted.c_str(), (int) formatted.size(), tokens.data(), (int) tokens.size(), true, true); }
    if (n_tok <= 0) return JNI_FALSE;
    tokens.resize(n_tok);

    llama_memory_clear(llama_get_memory(g_ctx), true);
    set_step("decoding prompt");
    llama_batch batch = llama_batch_init(512, 0, 1);
    auto push = [&](llama_token t, llama_pos pos, bool logits) {
        int i = batch.n_tokens;
        batch.token[i] = t;
        batch.pos[i] = pos;
        batch.n_seq_id[i] = 1;
        batch.seq_id[i][0] = 0;
        batch.logits[i] = logits;
        batch.n_tokens++;
    };
    int pos = 0;
    for (size_t i = 0; i < tokens.size();) {
        batch.n_tokens = 0;
        size_t chunk = std::min<size_t>(512, tokens.size() - i);
        for (size_t j = 0; j < chunk; j++) push(tokens[i + j], pos++, (i + j) == tokens.size() - 1);
        if (llama_decode(g_ctx, batch) != 0) { llama_batch_free(batch); return JNI_FALSE; }
        i += chunk;
    }

    llama_sampler * smpl = llama_sampler_chain_init(llama_sampler_chain_default_params());
    llama_sampler_chain_add(smpl, llama_sampler_init_top_k(40));
    llama_sampler_chain_add(smpl, llama_sampler_init_top_p(0.9f, 1));
    llama_sampler_chain_add(smpl, llama_sampler_init_temp(0.7f));
    llama_sampler_chain_add(smpl, llama_sampler_init_dist(1234));

    for (int k = 0; k < max_tokens; k++) {
        if (k % 32 == 0) {
            char s[160];
            snprintf(s, sizeof(s), "generating, token %d", k);
            set_step(s);
        }
        llama_token t = llama_sampler_sample(smpl, g_ctx, -1);
        if (llama_vocab_is_eog(g_vocab, t)) break;
        std::string piece = token_piece(t);
        // Ship the piece as raw bytes. NewStringUTF would mangle
        // any emoji or other non-BMP character in it.
        jbyteArray jb = env->NewByteArray((jsize) piece.size());
        if (jb) {
            env->SetByteArrayRegion(jb, 0, (jsize) piece.size(), (const jbyte *) piece.data());
            env->CallVoidMethod(self, on_token, jb);
            env->DeleteLocalRef(jb);
        }
        batch.n_tokens = 0;
        push(t, pos++, true);
        if (llama_decode(g_ctx, batch) != 0) break;
    }
    llama_sampler_free(smpl);
    llama_batch_free(batch);
    set_step("idle, last generate finished");
    return JNI_TRUE;
}

extern "C" JNIEXPORT void JNICALL
Java_net_itak_phoneagent_LlamaBridge_nativeFree(JNIEnv *, jobject) {
    if (g_ctx) { llama_free(g_ctx); g_ctx = nullptr; }
    if (g_model) { llama_model_free(g_model); g_model = nullptr; }
}
