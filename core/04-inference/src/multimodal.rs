//! Multimodal session path: loading an mmproj through libmtmd
//! and running one chat turn whose prompt carries image or
//! audio inputs.
//!
//! The call sequence follows tools/mtmd/mtmd-cli.cpp and
//! tools/mtmd/mtmd-helper.cpp at the pinned commit: build the
//! chat templated prompt with the mtmd default marker where
//! each media input belongs, decode each file into a bitmap
//! with mtmd_helper_bitmap_init_from_file, split the prompt
//! into chunks with mtmd_tokenize, then evaluate chunk by
//! chunk. Text chunks go through mtmd_helper_eval_chunk_single;
//! media chunks go through mtmd_encode_chunk, then
//! mtmd_helper_decode_image_chunk over the output embeddings.
//! Generation after the prompt reuses the same sampler chain
//! and batch_push as the text only path in session.rs.
//!
//! Diagnostics name only the media kind and byte size of each
//! input file. File contents and paths never reach the log.

use std::ffi::{CStr, CString};

use pa_config::Settings;

use crate::session::{batch_push, Session};
use crate::sys;
use crate::LoadError;

/// One media input for `generate_media`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaInput {
    /// Whether this input is an image or an audio clip.
    pub kind: MediaKind,
    /// Path of the media file on disk.
    pub path: String,
}

/// The kind of a media input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    /// A still image the projector encodes as vision tokens.
    Image,
    /// An audio clip the projector encodes as audio tokens.
    Audio,
}

impl MediaKind {
    /// The plain word for this kind, for step markers.
    pub fn label(self) -> &'static str {
        match self {
            MediaKind::Image => "image",
            MediaKind::Audio => "audio",
        }
    }
}

/// Support summary from a loaded mtmd context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaSupport {
    /// The projector accepts vision input.
    pub vision: bool,
    /// The projector accepts audio input.
    pub audio: bool,
    /// Audio sample rate in Hz, 0 when audio is unsupported.
    pub audio_sample_rate: i32,
}

impl Session {
    /// Load a model exactly like `load`, then create the mtmd
    /// context from the mmproj file. On mmproj failure the
    /// whole load fails: a multimodal load that cannot see or
    /// hear must not silently become a text only session.
    pub fn load_multimodal(
        model_path: &str,
        mmproj_path: &str,
        settings: &Settings,
        step: &dyn Fn(&str),
    ) -> Result<Session, LoadError> {
        let mut session = Session::load(model_path, settings, step)?;
        step("loading media projector");
        let Ok(c_path) = CString::new(mmproj_path) else {
            step("media projector load FAILED");
            return Err(LoadError::BadPath);
        };
        let mut params = unsafe { sys::mtmd_context_params_default() };
        params.n_threads = settings.n_threads as i32;
        let mtmd = unsafe { sys::mtmd_init_from_file(c_path.as_ptr(), session.model, params) };
        if mtmd.is_null() {
            step("media projector load FAILED");
            return Err(LoadError::ModelLoadFailed);
        }
        session.mtmd = mtmd;
        step("model and media projector loaded, idle");
        Ok(session)
    }

    /// Support summary of the loaded mtmd context. All false
    /// and 0 when no mmproj is loaded.
    pub fn media_support(&self) -> MediaSupport {
        if self.mtmd.is_null() {
            return MediaSupport {
                vision: false,
                audio: false,
                audio_sample_rate: 0,
            };
        }
        let vision = unsafe { sys::mtmd_support_vision(self.mtmd) };
        let audio = unsafe { sys::mtmd_support_audio(self.mtmd) };
        let rate = unsafe { sys::mtmd_get_audio_sample_rate(self.mtmd) };
        MediaSupport {
            vision,
            audio,
            audio_sample_rate: if audio && rate > 0 { rate } else { 0 },
        }
    }

    /// Run one chat turn with media inputs. An empty media
    /// slice behaves exactly like `generate`. Returns false
    /// when any stage fails, with a step marker in plain words.
    #[allow(clippy::too_many_arguments)]
    pub fn generate_media(
        &mut self,
        user_text: &[u8],
        media: &[MediaInput],
        max_tokens: u32,
        settings: &Settings,
        step: &dyn Fn(&str),
        on_piece: &mut dyn FnMut(&[u8]),
    ) -> bool {
        self.generate_media_thinking(user_text, media, max_tokens, settings, None, step, on_piece)
    }

    /// `generate_media` with a resolved thinking instruction
    /// for the turn (NG10 R3b), same contract as
    /// `Session::generate_thinking`.
    #[allow(clippy::too_many_arguments)]
    pub fn generate_media_thinking(
        &mut self,
        user_text: &[u8],
        media: &[MediaInput],
        max_tokens: u32,
        settings: &Settings,
        enable_thinking: Option<bool>,
        step: &dyn Fn(&str),
        on_piece: &mut dyn FnMut(&[u8]),
    ) -> bool {
        self.last_media_tokens = 0;
        // Same latch contract as the text path (KG17): a
        // media generate resets the token as it starts and
        // honors a cancel that lands while it runs.
        self.cancel_token.reset();
        self.last_generate_cancelled = false;
        if media.is_empty() {
            return self.generate_thinking(
                user_text,
                max_tokens,
                settings,
                enable_thinking,
                step,
                on_piece,
            );
        }
        if self.mtmd.is_null() {
            step("media generate FAILED: no media projector loaded");
            return false;
        }
        // Prompt text with one default marker per media input,
        // placed ahead of the user text, as mtmd-cli does when
        // the caller prompt carries no marker of its own.
        let marker = default_marker();
        let mut marked: Vec<u8> = Vec::new();
        for _ in media {
            marked.extend_from_slice(marker.as_bytes());
        }
        marked.extend_from_slice(user_text);
        let formatted =
            crate::prompt::format_prompt_thinking(self.model, &marked, settings, enable_thinking);
        let prompt: Vec<u8> = if formatted.is_empty() {
            marked.clone()
        } else {
            formatted
        };
        // The chat template may or may not preserve the marker.
        // When it drops the markers, fall back to the marked raw
        // text so the media still has a place in the prompt.
        let prompt: &[u8] = if count_markers(&prompt, &marker) == media.len() {
            &prompt
        } else {
            &marked
        };

        // The prefill shape (R3b), same as the text path: a
        // thinking render can end with the think block already
        // open; filter the stream from inside the block.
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

        // Decode every media file into a bitmap first, so a bad
        // file refuses the turn before any prompt work happens.
        let mut bitmaps: Vec<*mut sys::MtmdBitmap> = Vec::new();
        let mut videos: Vec<*mut sys::MtmdHelperVideo> = Vec::new();
        let cleanup = |bitmaps: &Vec<*mut sys::MtmdBitmap>,
                       videos: &Vec<*mut sys::MtmdHelperVideo>| {
            for b in bitmaps {
                if !b.is_null() {
                    unsafe { sys::mtmd_bitmap_free(*b) };
                }
            }
            for v in videos {
                if !v.is_null() {
                    unsafe { sys::mtmd_helper_video_free(*v) };
                }
            }
        };
        for input in media {
            let size = std::fs::metadata(&input.path).map(|m| m.len()).unwrap_or(0);
            step(&format!(
                "loading {} media, {} bytes",
                input.kind.label(),
                size
            ));
            let Ok(c_path) = CString::new(input.path.as_str()) else {
                step("media load FAILED: bad media path");
                cleanup(&bitmaps, &videos);
                return false;
            };
            let wrapper = unsafe {
                sys::mtmd_helper_bitmap_init_from_file(
                    self.mtmd,
                    c_path.as_ptr(),
                    false,
                    sys::mtmd_helper_init_opt_default(),
                )
            };
            if wrapper.bitmap.is_null() {
                step("media load FAILED");
                if !wrapper.video_ctx.is_null() {
                    unsafe { sys::mtmd_helper_video_free(wrapper.video_ctx) };
                }
                cleanup(&bitmaps, &videos);
                return false;
            }
            bitmaps.push(wrapper.bitmap);
            if !wrapper.video_ctx.is_null() {
                videos.push(wrapper.video_ctx);
            }
        }

        unsafe { sys::llama_memory_clear(sys::llama_get_memory(self.ctx), true) };
        step("decoding media prompt");

        let chunks = unsafe { sys::mtmd_input_chunks_init() };
        if chunks.is_null() {
            cleanup(&bitmaps, &videos);
            step("media tokenize FAILED");
            return false;
        }
        let input_text = sys::MtmdInputText {
            text: prompt.as_ptr() as *const std::ffi::c_char,
            text_len: prompt.len(),
            add_special: true,
            parse_special: true,
            _pad: [0; 6],
        };
        let bitmap_ptrs: Vec<*const sys::MtmdBitmap> =
            bitmaps.iter().map(|b| *b as *const _).collect();
        let tok_rc = unsafe {
            sys::mtmd_tokenize(
                self.mtmd,
                chunks,
                &input_text,
                bitmap_ptrs.as_ptr(),
                bitmap_ptrs.len(),
            )
        };
        if tok_rc != 0 {
            unsafe { sys::mtmd_input_chunks_free(chunks) };
            cleanup(&bitmaps, &videos);
            step("media tokenize FAILED");
            return false;
        }

        // Evaluate chunks in order, tracking the running
        // position and the media token total.
        let n_chunks = unsafe { sys::mtmd_input_chunks_size(chunks) };
        let mut n_past: sys::LlamaPos = 0;
        let mut media_tokens: usize = 0;
        let mut ok = true;
        for i in 0..n_chunks {
            let chunk = unsafe { sys::mtmd_input_chunks_get(chunks, i) };
            let kind = unsafe { sys::mtmd_input_chunk_get_type(chunk) };
            let is_last = i + 1 == n_chunks;
            let mut new_n_past = n_past;
            let rc = if kind == sys::MTMD_CHUNK_TEXT {
                unsafe {
                    sys::mtmd_helper_eval_chunk_single(
                        self.mtmd,
                        self.ctx,
                        chunk,
                        n_past,
                        0,
                        (settings.n_batch as i32).max(1),
                        is_last,
                        &mut new_n_past,
                    )
                }
            } else {
                media_tokens += unsafe { sys::mtmd_input_chunk_get_n_tokens(chunk) };
                let enc = unsafe { sys::mtmd_encode_chunk(self.mtmd, chunk) };
                if enc != 0 {
                    -1
                } else {
                    let embd = unsafe { sys::mtmd_get_output_embd(self.mtmd) };
                    unsafe {
                        sys::mtmd_helper_decode_image_chunk(
                            self.mtmd,
                            self.ctx,
                            chunk,
                            embd,
                            n_past,
                            0,
                            (settings.n_batch as i32).max(1),
                            &mut new_n_past,
                            None,
                            std::ptr::null_mut(),
                        )
                    }
                }
            };
            if rc != 0 {
                step("media prompt decode FAILED");
                ok = false;
                break;
            }
            n_past = new_n_past;
        }
        unsafe { sys::mtmd_input_chunks_free(chunks) };
        cleanup(&bitmaps, &videos);
        if !ok {
            return false;
        }
        self.last_media_tokens = media_tokens;
        step(&format!(
            "media prompt decoded, {media_tokens} media tokens"
        ));

        // Sampler chain in the same order as the text path.
        let smpl = unsafe {
            let s = sys::llama_sampler_chain_init(sys::llama_sampler_chain_default_params());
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
        let mut batch = unsafe { sys::llama_batch_init((settings.n_batch as i32).max(1), 0, 1) };
        let mut cancelled = false;
        for k in 0..max_tokens {
            if self.cancel_token.is_cancelled() {
                cancelled = true;
                break;
            }
            let pos = n_past + k as sys::LlamaPos;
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
            step(crate::session::CANCELLED_STEP);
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
}

/// The mtmd default media marker as an owned string.
fn default_marker() -> String {
    let ptr = unsafe { sys::mtmd_default_marker() };
    if ptr.is_null() {
        return "<__media__>".to_string();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

/// Count non overlapping marker copies in a prompt.
fn count_markers(prompt: &[u8], marker: &str) -> usize {
    if marker.is_empty() {
        return 0;
    }
    let needle = marker.as_bytes();
    let mut count = 0;
    let mut start = 0;
    while start + needle.len() <= prompt.len() {
        if &prompt[start..start + needle.len()] == needle {
            count += 1;
            start += needle.len();
        } else {
            start += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::count_markers;

    #[test]
    fn marker_count_matches_inserted_markers() {
        assert_eq!(count_markers(b"a<__media__>b<__media__>", "<__media__>"), 2);
        assert_eq!(count_markers(b"plain text", "<__media__>"), 0);
    }
}
