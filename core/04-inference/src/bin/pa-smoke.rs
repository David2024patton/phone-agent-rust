//! Host smoke harness for pa-inference: the same proof pattern as
//! the original build/smoke.cpp. Loads the real model file through
//! the Rust session, runs one chat turn, streams the pieces to
//! stdout, and prints SMOKE OK when generation succeeds.
//!
//! Build (from the repo root):
//!   PA_LLAMA_LIB_DIR=$HOME/workspace/phone-agent-rust/build/llama-host/bin \
//!   cargo build -p pa-inference --features smoke --bin pa-smoke
//! Run:
//!   LD_LIBRARY_PATH=$HOME/workspace/phone-agent-rust/build/llama-host/bin \
//!   ./target/debug/pa-smoke <model.gguf> [prompt]

use std::io::Write;

use pa_config::Settings;
use pa_inference::{Session, ThinkFilter};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let model = args.get(1).map(String::as_str).unwrap_or("");
    let prompt = args.get(2).map(String::as_str).unwrap_or("hi");
    if model.is_empty() {
        eprintln!("usage: pa-smoke <model.gguf> [prompt]");
        std::process::exit(64);
    }
    let settings = Settings::default();
    let step = |s: &str| eprintln!("step: {s}");
    let mut session = match Session::load(model, &settings, &step) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("SMOKE FAIL: load: {e}");
            std::process::exit(1);
        }
    };
    let mut filter = ThinkFilter::new();
    let mut stdout = std::io::stdout().lock();
    let mut visible: Vec<u8> = Vec::new();
    let ok = session.generate(
        prompt.as_bytes(),
        128,
        &settings,
        &step,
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
    let visible = String::from_utf8_lossy(&visible).into_owned();
    if ok && !visible.trim().is_empty() {
        println!("reply: {}", visible.trim());
        println!("SMOKE OK");
    } else {
        eprintln!("SMOKE FAIL: generate ok={ok}, visible={visible:?}");
        std::process::exit(1);
    }
}
