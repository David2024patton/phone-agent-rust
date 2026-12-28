//! WAV encoding: wraps mono i16 PCM in the canonical
//! 44-byte RIFF header the whisper.cpp door expects.
//!
//! One job only: bytes in, a complete little-endian WAV file
//! out. No resampling and no format choices; the sample rate
//! is the caller's, everything else is fixed by the format
//! (mono, 16-bit PCM, audio format 1).

/// Encode mono i16 `pcm` at `sample_rate_hz` as a WAV file.
///
/// The header is the canonical 44 bytes: RIFF chunk with the
/// total size, a 16-byte fmt chunk (PCM, one channel, byte
/// rate and block align derived from the rate), and the data
/// chunk carrying the samples little-endian.
pub fn encode_wav(pcm: &[i16], sample_rate_hz: u32) -> Vec<u8> {
    let data_len = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // audio format: PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // channels: mono
    out.extend_from_slice(&sample_rate_hz.to_le_bytes());
    out.extend_from_slice(&(sample_rate_hz * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in pcm {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    fn u16_at(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
    }

    #[test]
    fn header_is_the_canonical_44_bytes() {
        let wav = encode_wav(&[0, 1, -1, 32_767], 16_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u32_at(&wav, 16), 16); // fmt chunk size
        assert_eq!(u16_at(&wav, 20), 1); // PCM
        assert_eq!(u16_at(&wav, 22), 1); // mono
        assert_eq!(u32_at(&wav, 24), 16_000); // sample rate
        assert_eq!(u32_at(&wav, 28), 32_000); // byte rate
        assert_eq!(u16_at(&wav, 32), 2); // block align
        assert_eq!(u16_at(&wav, 34), 16); // bits per sample
        assert_eq!(&wav[36..40], b"data");
    }

    #[test]
    fn sizes_and_sample_bytes_are_right() {
        let pcm = [0i16, 1, -1, 32_767, -32_768];
        let wav = encode_wav(&pcm, 16_000);
        assert_eq!(wav.len(), 44 + pcm.len() * 2);
        // RIFF chunk size is the file size minus its own 8
        // bytes; the data chunk size is the sample bytes.
        assert_eq!(u32_at(&wav, 4) as usize, wav.len() - 8);
        assert_eq!(u32_at(&wav, 40) as usize, pcm.len() * 2);
        for (i, sample) in pcm.iter().enumerate() {
            let at = 44 + i * 2;
            assert_eq!(
                i16::from_le_bytes(wav[at..at + 2].try_into().unwrap()),
                *sample
            );
        }
    }

    #[test]
    fn empty_pcm_is_a_header_only_file() {
        let wav = encode_wav(&[], 16_000);
        assert_eq!(wav.len(), 44);
        assert_eq!(u32_at(&wav, 4), 36);
        assert_eq!(u32_at(&wav, 40), 0);
    }
}
