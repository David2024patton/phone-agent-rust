//! Parameter structs for the mtmd C API, copied field for field
//! from tools/mtmd/mtmd.h and tools/mtmd/mtmd-helper.h at the
//! pinned commit. Sizes were measured with a C probe against
//! the real headers: mtmd_context_params 96 bytes,
//! mtmd_input_text 24, mtmd_helper_init_opt 56,
//! mtmd_helper_bitmap_wrapper 16. The tests in sys::tests
//! assert those sizes.

use std::ffi::{c_char, c_void};

use super::mtmd_types::{MtmdBitmap, MtmdHelperVideo, MtmdProgressCallback};
use super::types::GgmlEvalCallback;

/// struct mtmd_context_params (96 bytes at the pinned commit).
/// Instances come from mtmd_context_params_default; this layout
/// exists so fields can be adjusted between calls.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MtmdContextParams {
    /// Run the projector on the GPU when one is present.
    pub use_gpu: bool,
    /// ggml_backend_dev_t, null means the default device.
    pub device: *mut c_void,
    /// Print encoder timings to the log.
    pub print_timings: bool,
    /// Pad to the n_threads offset (20).
    pub _pad0: [u8; 3],
    /// Threads for the projector.
    pub n_threads: i32,
    /// Deprecated marker slot, kept null.
    pub image_marker: *const c_char,
    /// Media marker text, null means the default marker.
    pub media_marker: *const c_char,
    /// enum llama_flash_attn_type.
    pub flash_attn_type: i32,
    /// Run a warmup encode pass after init.
    pub warmup: bool,
    /// Pad to the image_min_tokens offset (48).
    pub _pad1: [u8; 3],
    /// Minimum image tokens, 0 means from metadata.
    pub image_min_tokens: i32,
    /// Maximum image tokens, 0 means from metadata.
    pub image_max_tokens: i32,
    /// Backend scheduler evaluation callback.
    pub cb_eval: GgmlEvalCallback,
    /// User data for the evaluation callback.
    pub cb_eval_user_data: *mut c_void,
    /// Maximum output tokens in one encode batch.
    pub batch_max_tokens: i32,
    /// Pad to the progress_callback offset (80).
    pub _pad2: [u8; 4],
    /// Load progress callback.
    pub progress_callback: MtmdProgressCallback,
    /// User data for the progress callback.
    pub progress_callback_user_data: *mut c_void,
}

/// struct mtmd_input_text (24 bytes at the pinned commit).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MtmdInputText {
    /// Prompt text bytes, not required to be NUL terminated.
    pub text: *const c_char,
    /// Length of the text in bytes.
    pub text_len: usize,
    /// Add special tokens (BOS and friends).
    pub add_special: bool,
    /// Parse special tokens in the text.
    pub parse_special: bool,
    /// Pad to the struct size.
    pub _pad: [u8; 6],
}

/// struct mtmd_helper_video_init_params (48 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MtmdHelperVideoInitParams {
    /// Desired output frames per second for video input.
    pub fps_target: f32,
    /// Pad to the ffmpeg_bin_dir offset (8).
    pub _pad0: [u8; 4],
    /// Directory holding ffmpeg binaries, null means PATH.
    pub ffmpeg_bin_dir: *const c_char,
    /// Interval for timestamp text chunks in video input.
    pub timestamp_interval_ms: i64,
    /// Skip the video soundtrack when set.
    pub no_soundtrack: bool,
    /// Pad to the decoder offset (32).
    pub _pad1: [u8; 7],
    /// Custom video decoder, null means ffmpeg.
    pub decoder: *const c_void,
    /// Size frames from the stored size when set.
    pub no_pixel_aspect: bool,
    /// Pad to the struct size.
    pub _pad2: [u8; 7],
}

/// struct mtmd_helper_init_opt (56 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MtmdHelperInitOpt {
    /// Video input options.
    pub video_params: MtmdHelperVideoInitParams,
    /// Resample audio with the sinc resampler when set.
    pub audio_resample_sinc: bool,
    /// Pad to the struct size.
    pub _pad: [u8; 7],
}

/// struct mtmd_helper_bitmap_wrapper (16 bytes): the return
/// value of mtmd_helper_bitmap_init_from_file.
#[repr(C)]
pub struct MtmdHelperBitmapWrapper {
    /// The decoded bitmap, null on failure.
    pub bitmap: *mut MtmdBitmap,
    /// The video context for video files, else null.
    pub video_ctx: *mut MtmdHelperVideo,
}
