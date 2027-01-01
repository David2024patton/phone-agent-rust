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

/// The start symbol every grammar handed to
/// `generate_with_grammar` must define. A named constant so the
/// JNI and smoke callers, the tests, and a future dashboard all
/// read the same value.
pub const GRAMMAR_ROOT: &str = "root";

/// The step text written when a grammar cannot be built. The
/// constrained step is refused outright: it never runs
/// unconstrained.
pub const GRAMMAR_REFUSAL_STEP: &str = "grammar could not be built; the step was refused";

/// The step text written when a generate is cut mid step
/// by a cancel (KG17). The generate returns false, exactly
/// like a failed generate, and `last_generate_cancelled`
/// is what tells the two apart.
pub const CANCELLED_STEP: &str = "generate cancelled, stopped mid step";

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
    pub(crate) model: *mut sys::LlamaModel,
    pub(crate) ctx: *mut sys::LlamaContext,
    pub(crate) vocab: *const sys::LlamaVocab,
    pub(crate) mtmd: *mut sys::MtmdContext,
    pub(crate) last_media_tokens: usize,
    /// Whether the last generate's rendered prompt ended
    /// inside an open think block (the R3b prefill shape),
    /// so the turn's thought content arrived pre-opened and
    /// was filtered inside the session. The bridge ORs this
    /// into its own filter's thought record.
    pub(crate) last_prefill_thought: bool,
    /// The mid step cut for this session (KG17): the shell
    /// holds a clone of this token outside the session lock
    /// and cancels through it, and the generate loops check
    /// it once per token and once per prompt chunk.
    pub(crate) cancel_token: crate::cancel::CancelToken,
    /// Whether the last generate ended because the cancel
    /// token was set, as opposed to finishing or failing.
    pub(crate) last_generate_cancelled: bool,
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
        cp.n_batch = settings.n_batch.max(1);
        cp.n_threads = settings.n_threads as i32;
        cp.n_threads_batch = settings.n_threads as i32;
        let ctx = unsafe { sys::llama_init_from_model(model, cp) };
        if ctx.is_null() {
            step("context create FAILED");
            unsafe { sys::llama_model_free(model) };
            return Err(LoadError::ContextCreateFailed);
        }
        step("model loaded, idle");
        Ok(Session {
            model,
            ctx,
            vocab,
            mtmd: std::ptr::null_mut(),
            last_media_tokens: 0,
            last_prefill_thought: false,
            cancel_token: crate::cancel::CancelToken::new(),
            last_generate_cancelled: false,
        })
    }

    /// A clone of this session's cancel token (KG17). The
    /// clone shares the session's latch, so the holder can
    /// cancel a running generate without touching the
    /// session, which the generate itself has locked.
    pub fn cancel_token(&self) -> crate::cancel::CancelToken {
        self.cancel_token.clone()
    }

    /// Ask the running generate on this session to stop at
    /// its next token check. Safe from any thread.
    pub fn request_cancel(&self) {
        self.cancel_token.cancel();
    }

    /// Whether the last generate ended on a cancel rather
    /// than finishing or failing on its own.
    pub fn last_generate_cancelled(&self) -> bool {
        self.last_generate_cancelled
    }

    /// Token count media chunks took in the last
    /// `generate_media` call, or 0 when none ran yet.
    pub fn last_media_tokens(&self) -> usize {
        self.last_media_tokens
    }

    /// Whether an mmproj (mtmd) context is loaded.
    pub fn has_multimodal(&self) -> bool {
        !self.mtmd.is_null()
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
        self.generate_with_grammar(user_text, max_tokens, settings, None, step, on_piece)
    }

    /// `generate` with a resolved thinking instruction for
    /// the turn (NG10 R3b): Some(true) or Some(false) asks
    /// the prompt layer to render the model's template with
    /// enable_thinking set, for templates that declare the
    /// variable; None is exactly `generate`.
    pub fn generate_thinking(
        &mut self,
        user_text: &[u8],
        max_tokens: u32,
        settings: &Settings,
        enable_thinking: Option<bool>,
        step: &dyn Fn(&str),
        on_piece: &mut dyn FnMut(&[u8]),
    ) -> bool {
        self.generate_inner(
            user_text,
            max_tokens,
            settings,
            None,
            enable_thinking,
            step,
            on_piece,
        )
    }

    /// Run one chat turn, optionally constrained by a GBNF
    /// grammar. With `grammar` set, the grammar sampler goes
    /// first in the sampler chain, ahead of top-k, top-p, and
    /// temp, with dist still last. When the grammar cannot be
    /// built, the step text says so and the call returns false
    /// without generating: a constrained step that cannot be
    /// constrained does not run unconstrained. With no grammar
    /// this is exactly `generate`.
    #[allow(clippy::too_many_arguments)]
    pub fn generate_with_grammar(
        &mut self,
        user_text: &[u8],
        max_tokens: u32,
        settings: &Settings,
        grammar: Option<&str>,
        step: &dyn Fn(&str),
        on_piece: &mut dyn FnMut(&[u8]),
    ) -> bool {
        self.generate_inner(
            user_text, max_tokens, settings, grammar, None, step, on_piece,
        )
    }

    /// `generate_with_grammar` with a resolved thinking
    /// instruction for the turn (NG10 R3b), same contract as
    /// `generate_thinking`.
    #[allow(clippy::too_many_arguments)]
    pub fn generate_with_grammar_thinking(
        &mut self,
        user_text: &[u8],
        max_tokens: u32,
        settings: &Settings,
        grammar: Option<&str>,
        enable_thinking: Option<bool>,
        step: &dyn Fn(&str),
        on_piece: &mut dyn FnMut(&[u8]),
    ) -> bool {
        self.generate_inner(
            user_text,
            max_tokens,
            settings,
            grammar,
            enable_thinking,
            step,
            on_piece,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn generate_inner(
        &mut self,
        user_text: &[u8],
        max_tokens: u32,
        settings: &Settings,
        grammar: Option<&str>,
        enable_thinking: Option<bool>,
        step: &dyn Fn(&str),
        on_piece: &mut dyn FnMut(&[u8]),
    ) -> bool {
        // A cancel pressed against an earlier step must
        // never poison this one (KG17): the latch resets
        // as the generate starts, and only a cancel that
        // lands from here on cuts this generate.
        self.cancel_token.reset();
        self.last_generate_cancelled = false;
        let formatted =
            crate::prompt::format_prompt_thinking(self.model, user_text, settings, enable_thinking);
        let prompt: &[u8] = if formatted.is_empty() {
            user_text
        } else {
            &formatted
        };

        // The prefill shape (R3b): a thinking render can end
        // with the think block already open, so the model's
        // thought content streams without an opening tag and
        // only the closing tag appears. Run the pieces
        // through a filter that starts inside the block, the
        // same detection the original's bridge makes on its
        // rendered prompt, so the thought is held back from
        // the answer exactly as on the classic path.
        self.last_prefill_thought = false;
        let mut prefilter =
            if enable_thinking == Some(true) && crate::prompt::prompt_ends_inside_think(prompt) {
                let mut f = crate::think_filter::ThinkFilter::new();
                f.start_in_thought();
                self.last_prefill_thought = true;
                Some(f)
            } else {
                None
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

        // A zero batch size would never advance the decode
        // loop below, so clamp it to one token.
        let batch_size = (settings.n_batch as usize).max(1);
        let mut batch = unsafe { sys::llama_batch_init(batch_size as i32, 0, 1) };
        let mut pos: sys::LlamaPos = 0;

        // Prompt decode in batch-sized chunks; only the last prompt
        // token asks for logits.
        let mut i = 0;
        while i < tokens.len() {
            if self.cancel_token.is_cancelled() {
                unsafe { sys::llama_batch_free(batch) };
                self.last_generate_cancelled = true;
                step(CANCELLED_STEP);
                return false;
            }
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
        // settings standing in for its literals. A grammar sampler,
        // when one is requested, goes in first, ahead of the rest.
        let smpl = unsafe {
            let s = sys::llama_sampler_chain_init(sys::llama_sampler_chain_default_params());
            if let Some(grammar_text) = grammar {
                let grammar_sampler = build_grammar_sampler(self.vocab, grammar_text);
                if grammar_sampler.is_null() {
                    sys::llama_sampler_free(s);
                    sys::llama_batch_free(batch);
                    step(GRAMMAR_REFUSAL_STEP);
                    return false;
                }
                sys::llama_sampler_chain_add(s, grammar_sampler);
            }
            sys::llama_sampler_chain_add(
                s,
                sys::llama_sampler_init_top_k(settings.sampler_top_k as i32),
            );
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

        let mut cancelled = false;
        for k in 0..max_tokens {
            if self.cancel_token.is_cancelled() {
                cancelled = true;
                break;
            }
            if settings.step_pulse_tokens > 0 && k % settings.step_pulse_tokens == 0 {
                step(&format!("generating, token {k}"));
            }
            let t = unsafe { sys::llama_sampler_sample(smpl, self.ctx, -1) };
            if unsafe { sys::llama_vocab_is_eog(self.vocab, t) } {
                break;
            }
            if let Some(piece) = crate::prompt::token_piece(self.vocab, t) {
                match prefilter.as_mut() {
                    Some(f) => {
                        let visible = f.feed(&piece);
                        if !visible.is_empty() {
                            on_piece(&visible);
                        }
                    }
                    None => on_piece(&piece),
                }
            }
            batch.n_tokens = 0;
            batch_push(&mut batch, t, pos, true);
            pos += 1;
            if unsafe { sys::llama_decode(self.ctx, batch) } != 0 {
                break;
            }
        }
        if cancelled {
            unsafe {
                sys::llama_sampler_free(smpl);
                sys::llama_batch_free(batch);
            }
            self.last_generate_cancelled = true;
            step(CANCELLED_STEP);
            return false;
        }
        if let Some(mut f) = prefilter {
            let tail = f.flush();
            if !tail.is_empty() {
                on_piece(&tail);
            }
        }
        unsafe {
            sys::llama_sampler_free(smpl);
            sys::llama_batch_free(batch);
        }
        step("idle, last generate finished");
        true
    }

    /// Whether the last generate's prompt ended inside an
    /// open think block and its thought content was filtered
    /// inside the session (the R3b prefill shape).
    pub fn last_prefill_thought(&self) -> bool {
        self.last_prefill_thought
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            if !self.mtmd.is_null() {
                sys::mtmd_free(self.mtmd);
            }
            if !self.ctx.is_null() {
                sys::llama_free(self.ctx);
            }
            if !self.model.is_null() {
                sys::llama_model_free(self.model);
            }
        }
    }
}

/// Build the grammar sampler for one constrained turn. The
/// grammar and root C strings live only for the init call: the
/// sampler parses and keeps its own copy. A string that cannot
/// be handed to C (interior NUL) gives a null sampler, exactly
/// like a grammar that fails to parse, so the caller refuses
/// the step the same way for both.
fn build_grammar_sampler(vocab: *const sys::LlamaVocab, grammar: &str) -> *mut sys::LlamaSampler {
    let Ok(grammar_c) = CString::new(grammar) else {
        return std::ptr::null_mut();
    };
    let Ok(root_c) = CString::new(GRAMMAR_ROOT) else {
        return std::ptr::null_mut();
    };
    unsafe { sys::llama_sampler_init_grammar(vocab, grammar_c.as_ptr(), root_c.as_ptr()) }
}

/// Append one token to the batch, mirroring the bridge's push
/// lambda: one sequence, id 0, with the given logits flag.
pub(crate) fn batch_push(
    batch: &mut sys::LlamaBatch,
    token: sys::LlamaToken,
    pos: sys::LlamaPos,
    logits: bool,
) {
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

#[cfg(test)]
mod tests {
    use super::{CANCELLED_STEP, GRAMMAR_REFUSAL_STEP, GRAMMAR_ROOT};

    #[test]
    fn cancelled_step_says_the_generate_stopped_mid_step() {
        assert_eq!(CANCELLED_STEP, "generate cancelled, stopped mid step");
    }

    #[test]
    fn grammar_root_is_the_pinned_start_symbol() {
        assert_eq!(GRAMMAR_ROOT, "root");
    }

    #[test]
    fn grammar_refusal_step_says_the_step_was_refused() {
        assert_eq!(
            GRAMMAR_REFUSAL_STEP,
            "grammar could not be built; the step was refused"
        );
    }
}
