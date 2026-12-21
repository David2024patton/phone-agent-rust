//! Host proof harness for the Rust multimodal path: loads a
//! model plus mmproj pair through `load_multimodal`, asks one
//! question about an image through `generate_media`, then
//! transcribes an audio clip through `generate_media`, printing
//! each reply. This proves the Rust path, not the mtmd CLI.
//!
//! Build (from the repo root):
//!   PA_LLAMA_LIB_DIR=$HOME/workspace/phone-agent-rust/build/mtmd-build/bin \
//!   cargo build -p pa-inference --features smoke --bin pa-mtmd-proof
//! Run:
//!   LD_LIBRARY_PATH=$HOME/workspace/phone-agent-rust/build/mtmd-build/bin \
//!   ./target/debug/pa-mtmd-proof <model.gguf> <mmproj.gguf> <image> <audio>

use std::io::Write;

use pa_config::Settings;
use pa_inference::{MediaInput, MediaKind, Session, ThinkFilter};

fn run_turn(
    session: &mut Session,
    settings: &Settings,
    step: &dyn Fn(&str),
    prompt: &str,
    media: &[MediaInput],
    label: &str,
) -> bool {
    let mut filter = ThinkFilter::new();
    let mut stdout = std::io::stdout().lock();
    let mut visible: Vec<u8> = Vec::new();
    let ok = session.generate_media(
        prompt.as_bytes(),
        media,
        256,
        settings,
        step,
        &mut |piece: &[u8]| {
            let add = filter.feed(piece);
            visible.extend_from_slice(&add);
            let _ = stdout.write_all(&add);
            let _ = stdout.flush();
        },
    );
    let tail = filter.flush();
    visible.extend_from_slice(&tail);
    let _ = stdout.write_all(&tail);
    let _ = stdout.flush();
    println!();
    println!("media_tokens[{label}]: {}", session.last_media_tokens());
    let text = String::from_utf8_lossy(&visible);
    if ok && !text.trim().is_empty() {
        println!("PROOF OK [{label}]: {}", text.trim());
        true
    } else {
        eprintln!("PROOF FAIL [{label}]: ok={ok} visible={text:?}");
        false
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: pa-mtmd-proof <model.gguf> <mmproj.gguf> <image> <audio>");
        std::process::exit(64);
    }
    let settings = Settings::default();
    let step = |s: &str| eprintln!("step: {s}");
    let mut session = match Session::load_multimodal(&args[1], &args[2], &settings, &step) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("PROOF FAIL: load_multimodal: {e}");
            std::process::exit(1);
        }
    };
    let support = session.media_support();
    println!(
        "support: vision={} audio={} audio_sample_rate={}",
        support.vision, support.audio, support.audio_sample_rate
    );
    let image_ok = run_turn(
        &mut session,
        &settings,
        &step,
        "What event does this newspaper front page report?",
        &[MediaInput {
            kind: MediaKind::Image,
            path: args[3].clone(),
        }],
        "image",
    );
    let audio_ok = run_turn(
        &mut session,
        &settings,
        &step,
        "Transcribe exactly what is said in this audio clip.",
        &[MediaInput {
            kind: MediaKind::Audio,
            path: args[4].clone(),
        }],
        "audio",
    );
    if image_ok && audio_ok {
        println!("MTMD RUST PROOF OK");
    } else {
        std::process::exit(1);
    }
}
