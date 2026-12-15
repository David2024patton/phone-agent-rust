//! A loaded model and one chat session over the llama.cpp FFI.
//!
//! This is a behavior port of the JNI bridge (app-android/jni/
//! bridge.cpp) from the 0.6.0 app: same call sequence, same chat
//! template handling, same sampler chain, same step markers. The
//! step callback replaces the bridge's step file writes; the
//! caller (the Android core) owns where the marker lands.
//!
//! Text crosses this seam as raw UTF-8 bytes in both directions,
//! never through a modified-UTF-8 conversion, so emoji and other
//! non-BMP characters survive intact.

use std::ffi::CString;
use std::sync::Once;

use pa_config::Settings;

use crate::sys;

static BACKEND_INIT: Once = Once::new();

/// Why a model load failed. The variants name the stage that
/// refused, in plain words, for the diagnostics log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// The path itself cannot be handed to C (interior NUL).
    BadPath,
    /// llama_model_load_from_file returned null.
    ModelLoadFailed,
    /// llama_init_from_model returned null.
    ContextCreateFailed,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::BadPath => write!(f, "model path contains a NUL byte"),
            LoadError::ModelLoadFailed => write!(f, "model load FAILED"),
            LoadError::ContextCreateFailed => write!(f, "context create FAILED"),
        }
    }
}

impl std::error::Error for LoadError {}

/// A loaded model plus its context. Owns both handles and frees
/// them on drop, like nativeFree in the bridge.
pub struct Session {
    model: *mut sys::LlamaModel,
    ctx: *mut sys::LlamaContext,
    vocab: *const sys::LlamaVocab,
}

impl Session {
    /// Load a GGUF model and create a context sized by the named
    /// settings. The step callback receives the same markers the
    /// C++ bridge wrote ("loading model", "model loaded, idle",
    /// and the failure markers).
    pub fn load(
        model_path: &str,
        settings: &Settings,
        step: &dyn Fn(&str),
    ) -> Result<Session, LoadError> {
        BACKEND_INIT.call_once(|| unsafe { sys::llama_backend_init() });
        step("loading model");
        let c_path = CString::new(model_path).map_err(|_| LoadError::BadPath)?;
        let model = unsafe {
            sys::llama_model_load_from_file(c_path.as_ptr(), sys::llama_model_default_params())
        };
        if model.is_null() {
            step("model load FAILED");
            return Err(LoadError::ModelLoadFailed);
        }
        let vocab = unsafe { sys::llama_model_get_vocab(model) };
        let mut cp = unsafe { sys::llama_context_default_params() };
        cp.n_ctx = settings.n_ctx;
        cp.n_batch = settings.n_batch;
        cp.n_threads = settings.n_threads as i32;
        cp.n_threads_batch = settings.n_threads as i32;
        let ctx = unsafe { sys::llama_init_from_model(model, cp) };
        if ctx.is_null() {
            step("context create FAILED");
            unsafe { sys::llama_model_free(model) };
            return Err(LoadError::ContextCreateFailed);
        }
        step("model loaded, idle");
        Ok(Session { model, ctx, vocab })
    }

    /// Run one chat turn. The user text arrives as raw UTF-8 bytes;
    /// generated pieces leave through on_piece as raw UTF-8 bytes.
    /// Returns false when any stage fails, exactly like the bridge.
    pub fn generate(
        &mut self,
        user_text: &[u8],
        max_tokens: u32,
        settings: &Settings,
        step: &dyn Fn(&str),
        on_piece: &mut dyn FnMut(&[u8]),
    ) -> bool {
        let formatted = self.format_prompt(user_text, settings);
        let prompt: &[u8] = if formatted.is_empty() {
            user_text
        } else {
            &formatted
        };

        // Tokenize, growing the buffer if the first guess was low.
        let mut tokens: Vec<sys::LlamaToken> = vec![0; prompt.len() + 16];
        let mut n_tok = unsafe {
            sys::llama_tokenize(
                self.vocab,
                prompt.as_ptr() as *const std::ffi::c_char,
                prompt.len() as i32,
                tokens.as_mut_ptr(),
                tokens.len() as i32,
                true,
                true,
            )
        };
        if n_tok < 0 {
            tokens.resize((-n_tok) as usize, 0);
            n_tok = unsafe {
                sys::llama_tokenize(
                    self.vocab,
                    prompt.as_ptr() as *const std::ffi::c_char,
                    prompt.len() as i32,
                    tokens.as_mut_ptr(),
                    tokens.len() as i32,
                    true,
                    true,
                )
            };
        }
        if n_tok <= 0 {
            return false;
        }
        tokens.truncate(n_tok as usize);

        unsafe { sys::llama_memory_clear(sys::llama_get_memory(self.ctx), true) };
        step("decoding prompt");

        let batch_size = settings.n_batch as usize;
        let mut batch = unsafe { sys::llama_batch_init(settings.n_batch as i32, 0, 1) };
        let mut pos: sys::LlamaPos = 0;

        // Prompt decode in batch-sized chunks; only the last prompt
        // token asks for logits.
        let mut i = 0;
        while i < tokens.len() {
            batch.n_tokens = 0;
            let chunk = batch_size.min(tokens.len() - i);
            for j in 0..chunk {
                let last = i + j == tokens.len() - 1;
                batch_push(&mut batch, tokens[i + j], pos, last);
                pos += 1;
            }
            if unsafe { sys::llama_decode(self.ctx, batch) } != 0 {
                unsafe { sys::llama_batch_free(batch) };
                return false;
            }
            i += chunk;
        }

        // The sampler chain, in the bridge's order, with the named
        // settings standing in for its literals.
        let smpl = unsafe {
            let s = sys::llama_sampler_chain_init(sys::llama_sampler_chain_default_params());
            sys::llama_sampler_chain_add(s, sys::llama_sampler_init_top_k(settings.sampler_top_k as i32));
            sys::llama_sampler_chain_add(
                s,
                sys::llama_sampler_init_top_p(settings.sampler_top_p as f32, 1),
            );
            sys::llama_sampler_chain_add(
                s,
                sys::llama_sampler_init_temp(settings.sampler_temp as f32),
            );
            sys::llama_sampler_chain_add(s, sys::llama_sampler_init_dist(settings.sampler_seed));
            s
        };

        for k in 0..max_tokens {
            if settings.step_pulse_tokens > 0 && k % settings.step_pulse_tokens == 0 {
                step(&format!("generating, token {k}"));
            }
            let t = unsafe { sys::llama_sampler_sample(smpl, self.ctx, -1) };
            if unsafe { sys::llama_vocab_is_eog(self.vocab, t) } {
                break;
            }
            if let Some(piece) = self.token_piece(t) {
                on_piece(&piece);
            }
            batch.n_tokens = 0;
            batch_push(&mut batch, t, pos, true);
            pos += 1;
            if unsafe { sys::llama_decode(self.ctx, batch) } != 0 {
                break;
            }
        }
        unsafe {
            sys::llama_sampler_free(smpl);
            sys::llama_batch_free(batch);
        }
        step("idle, last generate finished");
        true
    }

    /// Apply the model's own chat template (system + user,
    /// generation prompt on). Returns an empty vector when the
    /// model has no template or the text cannot be a C string, so
    /// the caller falls back to the raw user text, as the bridge
    /// did.
    fn format_prompt(&self, user_text: &[u8], settings: &Settings) -> Vec<u8> {
        let tmpl = unsafe { sys::llama_model_chat_template(self.model, std::ptr::null()) };
        if tmpl.is_null() {
            return Vec::new();
        }
        let (Ok(system), Ok(user)) = (
            CString::new(settings.system_prompt.as_str()),
            CString::new(user_text),
        ) else {
            return Vec::new();
        };
        let msgs = [
            sys::LlamaChatMessage {
                role: c"system".as_ptr(),
                content: system.as_ptr(),
            },
            sys::LlamaChatMessage {
                role: c"user".as_ptr(),
                content: user.as_ptr(),
            },
        ];
        let need = unsafe {
            sys::llama_chat_apply_template(tmpl, msgs.as_ptr(), 2, true, std::ptr::null_mut(), 0)
        };
        if need <= 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; need as usize];
        let written = unsafe {
            sys::llama_chat_apply_template(
                tmpl,
                msgs.as_ptr(),
                2,
                true,
                buf.as_mut_ptr() as *mut std::ffi::c_char,
                need,
            )
        };
        if written <= 0 {
            return Vec::new();
        }
        // The bridge read the buffer back as a C string.
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        buf.truncate(end);
        buf
    }

    /// Render one token to its piece bytes.
    fn token_piece(&self, token: sys::LlamaToken) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; 256];
        let mut n = unsafe {
            sys::llama_token_to_piece(
                self.vocab,
                token,
                buf.as_mut_ptr() as *mut std::ffi::c_char,
                buf.len() as i32,
                0,
                true,
            )
        };
        if n < 0 {
            buf.resize((-n) as usize, 0);
            n = unsafe {
                sys::llama_token_to_piece(
                    self.vocab,
                    token,
                    buf.as_mut_ptr() as *mut std::ffi::c_char,
                    buf.len() as i32,
                    0,
                    true,
                )
            };
            if n < 0 {
                return None;
            }
        }
        buf.truncate(n as usize);
        Some(buf)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            if !self.ctx.is_null() {
                sys::llama_free(self.ctx);
            }
            if !self.model.is_null() {
                sys::llama_model_free(self.model);
            }
        }
    }
}

/// Append one token to the batch, mirroring the bridge's push
/// lambda: one sequence, id 0, with the given logits flag.
fn batch_push(batch: &mut sys::LlamaBatch, token: sys::LlamaToken, pos: sys::LlamaPos, logits: bool) {
    let i = batch.n_tokens as usize;
    unsafe {
        *batch.token.add(i) = token;
        *batch.pos.add(i) = pos;
        *batch.n_seq_id.add(i) = 1;
        *(*batch.seq_id.add(i)) = 0;
        *batch.logits.add(i) = i8::from(logits);
    }
    batch.n_tokens += 1;
}
