//! The extern function declarations: exactly the slice of the
//! llama.cpp C API the session uses, nothing more.

use std::ffi::{c_char, c_float};

use super::batch::{LlamaBatch, LlamaChatMessage};
use super::params::{LlamaContextParams, LlamaModelParams, LlamaSamplerChainParams};
use super::types::{LlamaContext, LlamaMemory, LlamaModel, LlamaSampler, LlamaToken, LlamaVocab};

extern "C" {
    /// Initialize the llama backend (call once).
    pub fn llama_backend_init();
    /// Default model params.
    pub fn llama_model_default_params() -> LlamaModelParams;
    /// Default context params.
    pub fn llama_context_default_params() -> LlamaContextParams;
    /// Load a model from a GGUF file.
    pub fn llama_model_load_from_file(
        path_model: *const c_char,
        params: LlamaModelParams,
    ) -> *mut LlamaModel;
    /// Free a loaded model.
    pub fn llama_model_free(model: *mut LlamaModel);
    /// Create a context from a loaded model.
    pub fn llama_init_from_model(
        model: *mut LlamaModel,
        params: LlamaContextParams,
    ) -> *mut LlamaContext;
    /// Free a context.
    pub fn llama_free(ctx: *mut LlamaContext);
    /// The context's memory (KV cache) handle.
    pub fn llama_get_memory(ctx: *const LlamaContext) -> *mut LlamaMemory;
    /// Clear the memory contents and, when data is set, its buffers.
    pub fn llama_memory_clear(mem: *mut LlamaMemory, data: bool);
    /// The model's vocabulary.
    pub fn llama_model_get_vocab(model: *const LlamaModel) -> *const LlamaVocab;
    /// The model's chat template, or null.
    pub fn llama_model_chat_template(
        model: *const LlamaModel,
        name: *const c_char,
    ) -> *const c_char;
    /// Whether the model's chat template declares
    /// enable_thinking support (the pa_chat_templates shim
    /// over llama.cpp's common layer, NG10 R3b): 1 yes, 0 no,
    /// -1 when the templates cannot be built for the model.
    pub fn pa_chat_templates_support_thinking(model: *const LlamaModel) -> i32;
    /// Render system and user through the model's jinja chat
    /// template with enable_thinking set (the same shim).
    /// Same buffer contract as llama_chat_apply_template.
    pub fn pa_chat_templates_apply_thinking(
        model: *const LlamaModel,
        system_text: *const c_char,
        user_text: *const c_char,
        enable_thinking: i32,
        out: *mut c_char,
        cap: i32,
    ) -> i32;
    /// Apply a chat template to messages.
    pub fn llama_chat_apply_template(
        tmpl: *const c_char,
        chat: *const LlamaChatMessage,
        n_msg: usize,
        add_ass: bool,
        buf: *mut c_char,
        length: i32,
    ) -> i32;
    /// Tokenize text. Returns the token count, or a negative number
    /// whose absolute value is the count that would have fit.
    pub fn llama_tokenize(
        vocab: *const LlamaVocab,
        text: *const c_char,
        text_len: i32,
        tokens: *mut LlamaToken,
        n_tokens_max: i32,
        add_special: bool,
        parse_special: bool,
    ) -> i32;
    /// Render one token to its text piece.
    pub fn llama_token_to_piece(
        vocab: *const LlamaVocab,
        token: LlamaToken,
        buf: *mut c_char,
        length: i32,
        lstrip: i32,
        special: bool,
    ) -> i32;
    /// True when the token ends generation.
    pub fn llama_vocab_is_eog(vocab: *const LlamaVocab, token: LlamaToken) -> bool;
    /// Allocate a batch that can hold n_tokens.
    pub fn llama_batch_init(n_tokens: i32, embd: i32, n_seq_max: i32) -> LlamaBatch;
    /// Free a batch from llama_batch_init.
    pub fn llama_batch_free(batch: LlamaBatch);
    /// Decode a batch. Zero means success.
    pub fn llama_decode(ctx: *mut LlamaContext, batch: LlamaBatch) -> i32;
    /// Default sampler chain params.
    pub fn llama_sampler_chain_default_params() -> LlamaSamplerChainParams;
    /// Create a sampler chain.
    pub fn llama_sampler_chain_init(params: LlamaSamplerChainParams) -> *mut LlamaSampler;
    /// Append a sampler to a chain (takes ownership).
    pub fn llama_sampler_chain_add(smpl: *mut LlamaSampler, add: *mut LlamaSampler);
    /// Top-k sampler.
    pub fn llama_sampler_init_top_k(k: i32) -> *mut LlamaSampler;
    /// Top-p sampler.
    pub fn llama_sampler_init_top_p(p: c_float, min_keep: usize) -> *mut LlamaSampler;
    /// Temperature sampler.
    pub fn llama_sampler_init_temp(t: c_float) -> *mut LlamaSampler;
    /// Distribution (final pick) sampler.
    pub fn llama_sampler_init_dist(seed: u32) -> *mut LlamaSampler;
    /// GBNF grammar sampler. Returns null when the grammar
    /// string fails to parse.
    pub fn llama_sampler_init_grammar(
        vocab: *const LlamaVocab,
        grammar_str: *const c_char,
        grammar_root: *const c_char,
    ) -> *mut LlamaSampler;
    /// Sample the next token from the last decode.
    pub fn llama_sampler_sample(
        smpl: *mut LlamaSampler,
        ctx: *mut LlamaContext,
        idx: i32,
    ) -> LlamaToken;
    /// Free a sampler or chain.
    pub fn llama_sampler_free(smpl: *mut LlamaSampler);
}
