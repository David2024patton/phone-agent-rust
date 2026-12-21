//! Opaque handles and chunk type constants for the mtmd C API
//! (tools/mtmd/mtmd.h at the pinned commit).

/// enum mtmd_input_chunk_type value for a text chunk.
pub const MTMD_CHUNK_TEXT: i32 = 0;
/// enum mtmd_input_chunk_type value for an image chunk.
pub const MTMD_CHUNK_IMAGE: i32 = 1;
/// enum mtmd_input_chunk_type value for an audio chunk.
pub const MTMD_CHUNK_AUDIO: i32 = 2;

/// Opaque mtmd context handle (struct mtmd_context).
#[repr(C)]
pub struct MtmdContext {
    _private: [u8; 0],
}

/// Opaque bitmap handle (struct mtmd_bitmap).
#[repr(C)]
pub struct MtmdBitmap {
    _private: [u8; 0],
}

/// Opaque image tokens handle (struct mtmd_image_tokens).
#[repr(C)]
pub struct MtmdImageTokens {
    _private: [u8; 0],
}

/// Opaque input chunk handle (struct mtmd_input_chunk).
#[repr(C)]
pub struct MtmdInputChunk {
    _private: [u8; 0],
}

/// Opaque input chunk list handle (struct mtmd_input_chunks).
#[repr(C)]
pub struct MtmdInputChunks {
    _private: [u8; 0],
}

/// Opaque helper video handle (struct mtmd_helper_video).
#[repr(C)]
pub struct MtmdHelperVideo {
    _private: [u8; 0],
}

/// Opaque decoded embedding batch (struct
/// mtmd_helper_embd_batch), only named for the callback type.
#[repr(C)]
pub struct MtmdHelperEmbdBatch {
    _private: [u8; 0],
}

/// Post decode callback for mtmd_helper_decode_image_chunk.
pub type MtmdHelperPostDecodeCallback = Option<
    unsafe extern "C" fn(
        batch: *const MtmdHelperEmbdBatch,
        user_data: *mut std::ffi::c_void,
    ) -> i32,
>;

/// Progress callback for mtmd context loading.
pub type MtmdProgressCallback =
    Option<unsafe extern "C" fn(progress: f32, user_data: *mut std::ffi::c_void) -> bool>;
